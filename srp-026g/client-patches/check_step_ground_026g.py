#!/usr/bin/env python3
"""Patch 153 (step_ground): a step whose body stands on something sounds
(docs/notes/footsteps.md, "Silent ground").

    python check_step_ground_026g.py <original survarium.exe>

step_manager::on_step (0x248AD0) run whole, in the original and in the
patched exe, on a made-up step manager, game world, match and ground: the
physics world's ray_test (0x75E20, its vtable +48h), the hit objects'
get_triangle_material (vtable +10h), the world's material manager (vtable
+1Ch), material_pair (0x306D50), the world user's emitter (vtable +8) and
emit_and_play_once (0x657C0) are stubs that record their calls, from
surfaces each with its height, collision group and mask, and material:

1. on_step's ray meets the ground: the patched exe's calls (each ray, each
   material read, the pair, the sound and its point and hud flag) are the
   original's, the memory and registers too; a pair without a sound stays
   silent in both;
2. its ray meets nothing: the original is silent; the patched exe steps on
   what the player's character controller stood on in its last walk step
   (patch 473, run whole, 0x7B730, in a world of one box under the body: a
   collision object, its game object's get_triangle_material): the pair of
   the foot and that material plays at the foot. A touched face
   without a material (3FFFh) takes the named hittable surface near the
   touch (group 30h, mask 8, from 10 cm over it to 30 cm under it): a beam
   under it at 0 cm, else its model's metal on the nearest ring (5 cm
   apart, eight looks each) beside it; with none within 30 cm (the strip
   2 m over the ground) it plays its own (material_pair's default), not the
   ground; third person: no hud flag. A walk step in the air clears it: the
   step is silent, as the original's;
3. nothing touched, nothing under the foot: silent in both;
4. water over the ground (the water-steps pack's surfaces, cgroup and
   cmask 1000h): every step's first look (group and mask 1000h, 2 m); 0.75 m
   of water over the bed wades, the pair of the foot and deep_water at the
   surface over the foot; 0.125 m over the ground, or water 0.5 m under a
   plank, is the game's step; no water: the look misses and the step goes
   on as before;
5. SKHID_STEP_LOG unset: GetEnvironmentVariableA once, at the first step,
   and no file is opened or written; set to `on`, each step writes its line
   (whose, movement id, view, foot material and place, each ray, the
   ground, what its pair plays).
"""
import struct
import sys

from unicorn import Uc, UC_ARCH_X86, UC_MODE_32, UC_HOOK_CODE, UC_PROT_ALL
from unicorn.x86_const import (UC_X86_REG_EAX, UC_X86_REG_EBP, UC_X86_REG_EBX, UC_X86_REG_ECX, UC_X86_REG_EDI,
                               UC_X86_REG_EDX, UC_X86_REG_EIP, UC_X86_REG_ESI, UC_X86_REG_ESP)

import check_closest_points_026g as shapes
import check_object_queries_026g as queries
import laid_world_026g as laid
import patch_026g as base

ON_STEP, RAY_TEST, MATERIAL_PAIR, EMIT, FREE = 0x248AD0, 0x75E20, 0x306D50, 0x657C0, 0xE0210
FOOT_STEP_RETURN = 0x2A6577                  # on_foot_step after its call of on_step (never run)
ENVIRONMENT, CREATE_FILE, WRITE_FILE, CLOSE_HANDLE, THREAD_SLOT = 0x8701B4, 0x870048, 0x870108, 0x870040, 0x870118
ENGINE_TSV = "engine_026g.tsv"

DATA = 0x30000000
DATA_SIZE = 0x40000
(MANAGER, WORLD, WORLD_VTABLE, GAME, USER, USER_VTABLE, MATCH, PHYSICS, PHYSICS_VTABLE, MATERIALS, OBJECT_VTABLE,
 EFFECT, LOGIC, STATE, PLAYER, CLIENT, POSITION, DIRECTION, SOUNDS, PAIRS, OBJECTS) = (DATA + 0x1000 * i for i in range(21))
GAME_SIZE = 0x6000
STUBS = 0x31000000
TRIANGLE, MANAGER_OF, EMITTER, IMPORT, FORBIDDEN, THREAD, WALKER_OF = (STUBS + 0x10 * i for i in range(7))
STACK = 0x21000000
CONTROLLER = 0x32000000                      # a bullet_character_controller (2C790h bytes)
WALK_STEP, GHOST_VTABLE = 0x7B730, 0x9E4920  # its updateAction; the class of its own object
HOLDER, BODIES = DATA + 0x20000, DATA + 0x21000
KEPT = {UC_X86_REG_EBX: 0x0B0B0B0B, UC_X86_REG_EDI: 0x0E0E0E0E, UC_X86_REG_EBP: 0x0019FF00}

ACTOR, ACTOR_LOCAL = 10, 42
DEFAULT, GROUND, METALL_THICK, CONCRETE, FOLIAGE_DRY, DEEP_WATER, UNNAMED = 11, 9, 18, 19, 49, 32, 0x3FFF
HITTABLE, WALKER, WATER = (8, 16), (2, 4), (0x1000, 0x1000)
FOOT = (10.0, 5.5, -3.0)
# where the walk step finds the body's flat underside on the box: a point of the disc, not its middle; which one is
# the cast's doing, as in the original (check_walk_step_026g.py)
TOUCHED = (10.14, 4.0, -3.0)


class Step:
    """on_step in one exe; each run one step over `surfaces`, a list of
    (height, (cgroup, cmask), material)."""

    def __init__(self, data, log=None):
        self.emu = emu = Uc(UC_ARCH_X86, UC_MODE_32)
        for _, rva, vsize, raw, rsize, _ in base.Headers(data).sections(data):
            start = base.IMAGE_BASE + rva
            emu.mem_map(start, (max(vsize, rsize) + 0xFFF) & ~0xFFF, UC_PROT_ALL)
            emu.mem_write(start, bytes(data[raw:raw + min(rsize, vsize or rsize)]))
        emu.mem_map(DATA, DATA_SIZE, UC_PROT_ALL)
        emu.mem_map(STUBS, 0x1000, UC_PROT_ALL)
        emu.mem_map(STACK, 0x10000, UC_PROT_ALL)
        emu.mem_map(CONTROLLER, 0x30000, UC_PROT_ALL)
        emu.mem_write(THREAD, bytes.fromhex("b801000000c3"))     # GetCurrentThreadId: mov eax,1 / ret
        self.log, self.environment, self.lines, self.forbidden = log, 0, [], []
        # every import the arena calls fails the check but the log's, the thread's and the heap's, whose world it walks in
        for line in open(ENGINE_TSV, encoding="utf-8"):
            cells = line.rstrip("\n").split("\t")
            if len(cells) > 4 and cells[4] == "import":
                self.word(int(cells[1], 16), FORBIDDEN)
        for slot, stub in ((ENVIRONMENT, IMPORT), (CREATE_FILE, IMPORT + 4), (WRITE_FILE, IMPORT + 8),
                           (CLOSE_HANDLE, IMPORT + 12), (THREAD_SLOT, THREAD)):
            self.word(slot, stub)
        self.laid = laid.InUnicorn(emu)
        emu.hook_add(UC_HOOK_CODE, self.code)
        self.world()

    def word(self, at, value):
        self.emu.mem_write(at, struct.pack("<I", value & 0xFFFFFFFF))

    def read(self, at):
        return struct.unpack("<I", bytes(self.emu.mem_read(at, 4)))[0]

    def floats(self, at, n=3):
        return struct.unpack(f"<{n}f", bytes(self.emu.mem_read(at, 4 * n)))

    def world(self):
        emu = self.emu
        emu.mem_write(DATA, bytes(DATA_SIZE))
        self.word(MANAGER + 4, WORLD)
        self.word(WORLD, WORLD_VTABLE)
        self.word(WORLD_VTABLE + 0x1C, MANAGER_OF)
        self.word(WORLD + 0x9C, GAME)
        self.word(WORLD + 0x4D4C, MATCH)
        self.word(GAME + 0x5350, USER)
        self.word(GAME + 0x53AC, CLIENT)
        self.word(CLIENT + 4, PLAYER)                              # the local player
        self.word(USER, USER_VTABLE)
        self.word(USER_VTABLE + 8, EMITTER)
        self.word(MATCH + 0x12C, MATERIALS)
        self.word(MATCH + 0x130, PHYSICS)
        self.word(PHYSICS, PHYSICS_VTABLE)
        self.word(PHYSICS_VTABLE + 0x48, RAY_TEST)
        self.word(OBJECT_VTABLE + 0x10, TRIANGLE)
        self.word(EFFECT + 0x38, LOGIC)                            # on_foot_step's effect: its logic state's
        self.word(LOGIC + 0x20, STATE)                             # movement id 2 (stand_run), its player
        self.word(STATE + 0x24, 2)
        self.word(EFFECT + 0x3C, PLAYER)
        # the player's body: its simulated feet under the foot, its controller on the ground
        emu.mem_write(PLAYER + 0x43C, struct.pack("<3f", FOOT[0], FOOT[1] - 0.25, FOOT[2]))
        self.word(PLAYER + 0x494, HOLDER)
        self.word(HOLDER, CONTROLLER)
        self.stands()
        emu.mem_write(DIRECTION, struct.pack("<3f", 0.0, 0.0, 1.0))
        # the pairs: (foot, ground) -> a sound; (42, 49) none, as the live data has it
        self.pairs = {}
        for i, (foot, ground, sound) in enumerate([(ACTOR_LOCAL, GROUND, 1), (ACTOR_LOCAL, DEFAULT, 2),
                                                   (ACTOR_LOCAL, METALL_THICK, 3), (ACTOR_LOCAL, CONCRETE, 4),
                                                   (ACTOR_LOCAL, FOLIAGE_DRY, 0), (ACTOR, METALL_THICK, 5),
                                                   (ACTOR, DEFAULT, 6), (ACTOR_LOCAL, DEEP_WATER, 7),
                                                   (ACTOR, DEEP_WATER, 8)]):
            pair = PAIRS + 0x100 * i
            self.pairs[(foot, ground)] = pair
            if sound:
                self.word(pair + 0x20, SOUNDS + 0x100 * sound)
                self.word(SOUNDS + 0x100 * sound + 0xD0, 1)        # its reference count
        self.objects = {}

    def stands(self):
        """The controller as one that stands: its support's normal, no speed."""
        self.emu.mem_write(CONTROLLER + 0x2C710, struct.pack("<3f", 0.0, 1.0, 0.0))
        self.emu.mem_write(CONTROLLER + 0x2C770, bytes(12))

    def code(self, emu, address, size, _):
        sp = emu.reg_read(UC_X86_REG_ESP)
        args = [self.read(sp + 4 * i) for i in range(1, 9)]
        if address == RAY_TEST:
            self.ray_test(emu, args)
            self.ret(32)
        elif address == TRIANGLE:
            this = emu.reg_read(UC_X86_REG_ECX)
            self.calls.append(("material", this, args[0], args[1] & 0xFF))
            self.ret(8, self.objects[this])
        elif address == WALKER_OF:
            self.ret(8, 0)
        elif address == MANAGER_OF:
            self.calls.append(("materials", emu.reg_read(UC_X86_REG_ECX)))
            self.ret(0, MATERIALS)
        elif address == MATERIAL_PAIR:
            foot, ground = emu.reg_read(UC_X86_REG_EDX) & 0xFFFF, emu.reg_read(UC_X86_REG_EDI) & 0xFFFF
            assert emu.reg_read(UC_X86_REG_ECX) == MATERIALS, "material_pair's manager"
            self.calls.append(("pair", foot, ground))
            # an id of no material steps as default; a foot of no pair, none
            known = ground in (GROUND, DEFAULT, METALL_THICK, CONCRETE, FOLIAGE_DRY, DEEP_WATER)
            self.ret(0, self.pairs.get((foot, ground if known else DEFAULT), 0))
        elif address == EMITTER:
            self.ret(0, 0x7777)
        elif address == EMIT:
            self.calls.append(("sound", args[0], self.floats(args[1]), args[2], emu.reg_read(UC_X86_REG_ECX)))
            self.ret(12)
        elif address == IMPORT:                                    # GetEnvironmentVariableA(name, buffer, size)
            name = bytes(emu.mem_read(args[0], 32)).split(b"\0")[0]
            self.environment += 1
            value = self.log if name == b"SKHID_STEP_LOG" else None
            if value is None:
                self.ret(12, 0)
            else:
                emu.mem_write(args[1], value + b"\0")
                self.ret(12, len(value))
        elif address == IMPORT + 4:                                # CreateFileA: 7 arguments, a handle
            self.ret(28, 0x1234)
        elif address == IMPORT + 8:                                # WriteFile(file, bytes, size, &written, 0)
            self.lines.append(bytes(emu.mem_read(args[1], args[2])).decode())
            self.word(args[3], args[2])
            self.ret(20, 1)
        elif address == IMPORT + 12:                               # CloseHandle
            self.ret(4, 1)
        elif address in (FORBIDDEN, FREE):
            self.forbidden.append(hex(address))
            emu.emu_stop()
        elif address == FOOT_STEP_RETURN:
            self.returned = True
            emu.emu_stop()

    def ret(self, pops, eax=None):
        emu = self.emu
        sp = emu.reg_read(UC_X86_REG_ESP)
        if eax is not None:
            emu.reg_write(UC_X86_REG_EAX, eax)
        emu.reg_write(UC_X86_REG_ESP, sp + 4 + pops)
        emu.reg_write(UC_X86_REG_EIP, self.read(sp))

    def ray_test(self, emu, args):
        """The highest surface the ray meets, as ray_test writes its result."""
        result, origin, direction, length = args[0], self.floats(args[1]), self.floats(args[2]), \
            struct.unpack("<f", struct.pack("<I", args[3]))[0]
        group, mask, delegate, unflipped = args[4] & 0xFFFF, args[5] & 0xFFFF, args[6], args[7] & 0xFF
        assert emu.reg_read(UC_X86_REG_ECX) == PHYSICS, "ray_test's world"
        assert direction == (0.0, -1.0, 0.0) and delegate == 0 and unflipped == 1, (direction, delegate, unflipped)
        self.calls.append(("ray", origin, round(length, 4), group, mask))
        met = [(height, obj) for height, (cgroup, cmask), obj, (west, east) in self.surfaces
               if cgroup & mask and cmask & group and origin[1] - length <= height <= origin[1]
               and west <= origin[0] <= east]
        if not met:
            self.word(result + 0xC, 0)
            self.word(result + 0x1C, 0)
            return
        height, obj = max(met)
        emu.mem_write(result, struct.pack("<3f", origin[0], height, origin[2]))
        emu.mem_write(result + 0xC, struct.pack("<f", (origin[1] - height) / length))
        emu.mem_write(result + 0x10, struct.pack("<3f", 0.0, 1.0, 0.0))
        self.word(result + 0x1C, obj)
        self.word(result + 0x20, 7)
        emu.mem_write(result + 0x24, b"\0")

    def walks(self, touched=None):
        """The controller's walk step, on a box with its top at `touched` (a
        material, a point of the game's space), or in the air (None). The
        calls the material read made."""
        emu, box = self.emu, shapes.Shape(shapes.BOX, (1.96, 0.46, 1.96), 0.04)
        self.calls = []
        material, at = touched or (None, FOOT)
        world, leaf, proxy, body, shape, made_by, listed = (BODIES + 0x200 * i for i in range(7))
        place = (shapes.IDENTITY, (at[0], at[1] - 0.5, -at[2]))
        emu.mem_write(world, queries.world_of(world, 0, leaf if touched else 0, listed))
        emu.mem_write(listed, struct.pack("<2I", 1 if touched else 0, body))
        emu.mem_write(leaf, queries.floats4([-1e3] * 3, [1e3] * 3) + struct.pack("<4I", 0, proxy, 0, 0))
        emu.mem_write(proxy, struct.pack("<I2H", body, 2, 0xFFFF))
        emu.mem_write(body, queries.object_of(place, proxy, shape, made_by, leaf))
        emu.mem_write(shape, box.bytes(0))
        self.word(made_by, OBJECT_VTABLE)
        self.word(OBJECT_VTABLE + 0x14, WALKER_OF)
        self.objects[made_by] = material
        # a standing body 0.76 m wide and 1.8 m high, its feet at the point, on its way along x
        emu.mem_write(CONTROLLER, bytes(0x210))
        emu.mem_write(CONTROLLER + 0x20, struct.pack("<3f", 0.01, 0.0, 0.0))
        emu.mem_write(CONTROLLER + 0x60, struct.pack("<4f", 0.76, 1.8, 0.76, 1.1))
        self.word(CONTROLLER + 0x70, GHOST_VTABLE)
        emu.mem_write(CONTROLLER + 0xB0, struct.pack("<3f", at[0] - 0.01, at[1] + 0.9, -at[2]))
        emu.mem_write(CONTROLLER + 0x1D0, struct.pack("<3f", 0.38, 0.52, 0.38))
        emu.mem_write(CONTROLLER + 0x202, b"\1")
        emu.mem_write(CONTROLLER + 0x2C704, struct.pack("<2f", 0.05, 9.8))
        self.stands()
        world, sp = self.laid.asked(world), STACK + 0x8000
        emu.mem_write(sp, struct.pack("<2If", FORBIDDEN + 8, world, 0.05))
        emu.reg_write(UC_X86_REG_ECX, CONTROLLER)
        emu.reg_write(UC_X86_REG_ESP, sp)
        emu.emu_start(WALK_STEP, FORBIDDEN + 8, count=20_000_000)
        assert not self.forbidden, f"an import or free called: {self.forbidden}"
        assert emu.reg_read(UC_X86_REG_EIP) == FORBIDDEN + 8, hex(emu.reg_read(UC_X86_REG_EIP))
        self.stands()
        return self.calls

    def run(self, surfaces, foot=ACTOR_LOCAL, view=0):
        """One step of the foot material `foot` at FOOT over `surfaces`, each
        everywhere or from west to east (x): the calls it made."""
        emu = self.emu
        self.calls, self.returned = [], False
        self.surfaces = []
        for i, (height, groups, material, *across) in enumerate(surfaces):
            obj = OBJECTS + 0x40 * i
            self.word(obj, OBJECT_VTABLE)
            self.objects[obj] = material
            self.surfaces.append((height, groups, obj, across[0] if across else (-1e9, 1e9)))
        emu.mem_write(POSITION, struct.pack("<3f", *FOOT))
        sp = STACK + 0x8000
        emu.mem_write(STACK, b"\xCC" * 0x8000)                     # on_step's frame: whatever was there
        arguments = [DIRECTION, foot, view]
        emu.mem_write(sp, struct.pack("<4I", FOOT_STEP_RETURN, *arguments))
        before = bytes(emu.mem_read(DATA, DATA_SIZE))
        for reg, value in KEPT.items():
            emu.reg_write(reg, value)
        emu.reg_write(UC_X86_REG_ESI, EFFECT)                       # on_foot_step's, which on_step pushes
        emu.reg_write(UC_X86_REG_ECX, MANAGER)
        emu.reg_write(UC_X86_REG_EAX, POSITION)
        emu.reg_write(UC_X86_REG_EDX, 0)
        emu.reg_write(UC_X86_REG_ESP, sp)
        emu.emu_start(ON_STEP, 0, count=2_000_000)
        assert not self.forbidden, f"an import or free called: {self.forbidden}"
        assert self.returned, hex(emu.reg_read(UC_X86_REG_EIP))
        kept = {reg: emu.reg_read(reg) for reg in KEPT}
        assert kept == KEPT and emu.reg_read(UC_X86_REG_ESI) == EFFECT, "a register the caller keeps"
        assert emu.reg_read(UC_X86_REG_ESP) == sp + 4 + 12, "ret 0Ch"
        assert bytes(emu.mem_read(DATA, DATA_SIZE)) == before, "on_step wrote the objects"
        return self.calls


def sound(pair_sound, at, view=0):
    """The calls of a played sound: the manager, the pair, then the emit."""
    return [("sound", SOUNDS + 0x100 * pair_sound, at, int(view == 0), WORLD + 0x94)]


def near(calls):
    """The calls with a ray's start to the millimetre: where a body touches is a sum of floats."""
    return [("ray", tuple(round(v, 3) for v in call[1]), *call[2:]) if call[0] == "ray" else call for call in calls]


def game_ray(length=2.0, group=0x30, mask=8):
    return ("ray", (FOOT[0], FOOT[1] + 1.0, FOOT[2]), length, group, mask)


WATER_RAY = game_ray(2.0, 0x1000, 0x1000)
AT_FOOT = FOOT


def main():
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    original = open(sys.argv[1], "rb").read()
    code = open(base.default_bin("section"), "rb").read()
    built, _ = base.build(original, "section", code, None, open(base.late_join_bin(), "rb").read())

    def material(i, triangle=7):
        return ("material", OBJECTS + 0x40 * i, triangle, 0)

    concrete = [(5.25, HITTABLE, CONCRETE)]
    walker_metal = [(5.25, WALKER, METALL_THICK), (3.0, HITTABLE, GROUND)]
    walker_bare = [(5.25, WALKER, UNNAMED), (4.0, HITTABLE, METALL_THICK)]
    walker_alone = [(5.25, WALKER, UNNAMED), (-1.0, HITTABLE, GROUND)]
    air = [(3.0, HITTABLE, GROUND), (2.0, WALKER, METALL_THICK)]
    dry = [(5.25, HITTABLE, FOLIAGE_DRY)]
    pond = [(6.0, WATER, DEEP_WATER), (5.25, HITTABLE, GROUND)]
    film = [(5.625, WATER, DEEP_WATER), (5.5, HITTABLE, GROUND)]
    plank = [(4.75, WATER, DEEP_WATER), (5.25, HITTABLE, CONCRETE)]

    print("the original exe (step_manager::on_step 0x248AD0)")
    game = Step(original)
    hit_calls = game.run(concrete)
    want = [game_ray(), material(0), ("materials", WORLD), ("pair", ACTOR_LOCAL, CONCRETE)] + \
        sound(4, (FOOT[0], 5.25, FOOT[2]))
    assert hit_calls == want, hit_calls
    dry_calls = game.run(dry)
    assert dry_calls == [game_ray(), material(0), ("materials", WORLD), ("pair", ACTOR_LOCAL, FOLIAGE_DRY)], dry_calls
    third_calls = game.run(concrete, foot=ACTOR, view=1)
    for surfaces in (walker_metal, walker_bare, walker_alone, air):
        assert game.run(surfaces) == [game_ray()], surfaces
    pond_calls = game.run(pond)
    assert pond_calls == [game_ray(), material(1), ("materials", WORLD), ("pair", ACTOR_LOCAL, GROUND)] + \
        sound(1, (FOOT[0], 5.25, FOOT[2])), pond_calls
    print("  ok its ray meets the ground: the pair's sound at the hit; a pair without a sound: silent;")
    print("     a walker-only floor, an unnamed one, nothing under the foot: one ray, silent;")
    print("     in the pond its ray meets the bed (the water's collision is for the water look alone)")

    print("the patched exe, SKHID_STEP_LOG unset")
    ours = Step(bytes(built))
    def looked(calls):
        """The original's calls with the water look, which met nothing, after its ray."""
        return calls[:1] + [WATER_RAY] + calls[1:]

    assert ours.run(concrete) == looked(hit_calls), "a ray that met the ground: the game's own calls"
    assert ours.environment == 1, "the switch read at the first step"
    assert ours.run(dry) == looked(dry_calls) and ours.run(concrete, foot=ACTOR, view=1) == looked(third_calls)
    print("  ok its ray meets the ground: the water look (1000h/1000h, 2 m) meets nothing, then every call the")
    print("     original's, the hud flag by the view; a silent pair silent")
    calls = ours.run(pond)
    assert calls == [game_ray(), WATER_RAY, material(0), ("materials", WORLD), ("pair", ACTOR_LOCAL, DEEP_WATER)] + \
        sound(7, (FOOT[0], 6.0, FOOT[2])), calls
    calls = ours.run(pond, foot=ACTOR, view=1)
    assert calls == [game_ray(), WATER_RAY, material(0), ("materials", WORLD), ("pair", ACTOR, DEEP_WATER)] + \
        sound(8, (FOOT[0], 6.0, FOOT[2]), view=1), calls
    print("  ok 0.75 m of water over the bed: deep_water at the surface over the foot, first and third person")
    calls = ours.run(film)
    assert calls == [game_ray(), WATER_RAY, material(0), material(1), ("materials", WORLD),
                     ("pair", ACTOR_LOCAL, GROUND)] + sound(1, (FOOT[0], 5.5, FOOT[2])), calls
    calls = ours.run(plank)
    assert calls == [game_ray(), WATER_RAY, material(0), material(1), ("materials", WORLD),
                     ("pair", ACTOR_LOCAL, CONCRETE)] + sound(4, (FOOT[0], 5.25, FOOT[2])), calls
    print("  ok 0.125 m of water over the ground, water 0.5 m under a plank: the game's step")
    # what the controller stood on: a named walker face (a wagon's walker top given metall_thick), the
    # walkway's strip without a material over its metal beam
    metal_touch = (METALL_THICK, (FOOT[0], 4.0, FOOT[2]))
    strip_touch = (UNNAMED, (FOOT[0], 4.0, FOOT[2]))
    beam = [(4.0, HITTABLE, METALL_THICK), (-1.0, HITTABLE, GROUND)]
    over_ground = [(2.0, HITTABLE, GROUND)]
    # the model's own metal 10 cm beside the touch (+x), 2 cm under it, the ground 2 m under
    beside = [(3.98, HITTABLE, METALL_THICK, (TOUCHED[0] + 0.08, TOUCHED[0] + 0.12)), (2.0, HITTABLE, GROUND)]

    def f32(value):
        return struct.unpack("<f", struct.pack("<f", value))[0]

    def near_rays(rings):
        """The looks near the touch: under it, then `rings` rings of eight
        (5 cm apart), from 10 cm over the touch to 30 cm under it."""
        d = f32(0.5 ** 0.5)
        directions = [(1.0, 0.0), (d, d), (0.0, 1.0), (-d, d), (-1.0, 0.0), (-d, -d), (0.0, -1.0), (d, -d)]
        at = [(0.0, 0.0)] + [(f32(dx * f32(0.05 * (k + 1))), f32(dz * f32(0.05 * (k + 1))))
                             for k in range(rings) for dx, dz in directions]
        return [("ray", (f32(TOUCHED[0] + dx), f32(4.1), f32(TOUCHED[2] + dz)), 0.4, 0x30, 8) for dx, dz in at]
    assert ours.walks(metal_touch) == [("material", BODIES + 0x200 * 5, 0, 1)], "the touch's material read"
    calls = ours.run(air)
    assert calls == [game_ray(), WATER_RAY, ("materials", WORLD), ("pair", ACTOR_LOCAL, METALL_THICK)] + \
        sound(3, AT_FOOT), calls
    print("  ok its ray meets nothing: what the controller's walk step ended on, metall_thick at the foot")
    calls = ours.run(air, foot=ACTOR, view=1)
    assert calls == [game_ray(), WATER_RAY, ("materials", WORLD), ("pair", ACTOR, METALL_THICK)] + \
        sound(5, AT_FOOT, view=1), calls
    print("  ok the same in third person: a point sound at the foot")
    ours.walks(strip_touch)
    calls = near(ours.run(beam))
    assert calls == near([game_ray(), WATER_RAY] + near_rays(0)) + [material(0), ("materials", WORLD),
                     ("pair", ACTOR_LOCAL, METALL_THICK)] + sound(3, AT_FOOT), calls
    print("  ok a touched face without a material (the walkway's strip) over its metal beam at 0 cm: the beam")
    print("     (30h/8, from 10 cm over the touch to 30 cm under it), at the foot")
    calls = near(ours.run(beside))
    rays = near(near_rays(2))                                            # each hit's material read at its ray
    assert calls == [game_ray(), WATER_RAY] + rays[:10] + [material(0)] + rays[10:] + [("materials", WORLD),
                     ("pair", ACTOR_LOCAL, METALL_THICK)] + sound(3, AT_FOOT), calls
    print("  ok its model's metal 10 cm beside it: the rings of 5 and 10 cm, the metal, not the ground 2 m under")
    calls = near(ours.run(over_ground))
    assert calls == near([game_ray(), WATER_RAY] + near_rays(6)) + [("materials", WORLD),
                     ("pair", ACTOR_LOCAL, UNNAMED)] + sound(2, AT_FOOT), calls
    print("  ok the strip 2 m over the ground, nothing within 30 cm: not the ground, its own (3FFFh),")
    print("     which material_pair steps as default")
    assert ours.walks(None) == [] and ours.run(air) == [game_ray(), WATER_RAY], "a jump: no touch, silent"
    print("  ok a walk step in the air: nothing touched, silent")
    assert ours.environment == 1 and not ours.lines, "the log: off, nothing written"
    print("  ok the switch read once; no file opened or written")

    print("the patched exe, SKHID_STEP_LOG=on")
    logged = Step(bytes(built), log=b"on")
    head = ("srp: step: own foot, movement 2, first person, foot 42 at 1000 550 -300 cm; root 1000 525 -300 cm, "
            "foot-root 0 25 0 cm; support y x100 100, velocity y 0 cm/s, on_ground")
    for touched, surfaces, foot, view, want in [
            (None, concrete, ACTOR_LOCAL, 0, "; no contact; game met 19 at 25 cm; water missed; ground 19 (game): plays"),
            (None, dry, ACTOR_LOCAL, 0,
             "; no contact; game met 49 at 25 cm; water missed; ground 49 (game): silent, the pair has no sound"),
            (metal_touch, air, ACTOR_LOCAL, 0,
             "; contact 18 at 1013 400 -300 cm; game missed; water missed; ground 18 (touched): plays"),
            (strip_touch, beam, ACTOR_LOCAL, 0, "; contact 16383 at 1013 400 -300 cm; game missed; water missed; "
             "near the touch met 18 at 0 cm, 0 cm across; ground 18 (near the touch): plays"),
            (strip_touch, beside, ACTOR_LOCAL, 0, "; contact 16383 at 1013 400 -300 cm; game missed; water missed; "
             "near the touch met 18 at 1 cm, 10 cm across; ground 18 (near the touch): plays"),
            (strip_touch, over_ground, ACTOR_LOCAL, 0, "; contact 16383 at 1013 400 -300 cm; game missed; water "
             "missed; near the touch missed; ground 16383 (touched): plays"),
            (None, air, ACTOR_LOCAL, 0, "; no contact; game missed; water missed; nothing under the foot, no contact: silent"),
            (metal_touch, air, ACTOR, 1,
             "; contact 18 at 1013 400 -300 cm; game missed; water missed; ground 18 (touched): plays"),
            (None, pond, ACTOR_LOCAL, 0, "; no contact; game met 9 at 25 cm; water met 32 at -50 cm; ground 32 (wading): plays"),
            (None, film, ACTOR_LOCAL, 0, "; no contact; game met 9 at 0 cm; water met 32 at -12 cm; ground 9 (game): plays")]:
        logged.walks(touched)
        logged.lines = []
        logged.run(surfaces, foot=foot, view=view)
        line = head.replace("first person, foot 42", "third person, foot 10") if view else head
        assert logged.lines == [line + want + "\r\n"], logged.lines
        print("  ok", logged.lines[0].rstrip())


if __name__ == "__main__":
    main()
