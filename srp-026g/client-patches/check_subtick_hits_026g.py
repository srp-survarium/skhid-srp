#!/usr/bin/env python3
"""Patch 103 (rust/patches/src/subtick_hits.rs, docs/notes/subtick_bullet_hits.md):
a bullet meets a player where he stood when it crossed him. Runs
bullet::check_collision's ray test (0x32D5E5, after the ray's end is made,
to 0x32D631, past the site `bullet.ray_traced` 0x32D627 and its two moves)
in the original exe and in the patched one, with Unicorn, from the same
state.

    python check_subtick_hits_026g.py <original survarium.exe>

The ray test is the game's own code end to end: bullet_physics_world::
ray_test 0x75E20 (its closest-ray callback 0x75B40, needsCollision
0x75BD0, addSingleResult 0x75C40), btCollisionWorld::rayTest 0xA33A0,
btSingleRayCallback 0xA3050 / process 0xA3310 and Bullet's rayTestSingle
0xA02D0 with its GJK cast. Made up: the collision world's broadphase (its
rayTest a stub that hands every object to process, in order: the culling
of btDbvtBroadphase only skips objects the ray misses), the objects
(btCollisionObject +10h transform made by the game's from_vostok 0x74470,
+0C8h proxy, +0CCh a btSphereShape of the exe's vtable 0x9E2FCC, +0F8h the
game object), a hit model's delegate (the boost function needsCollision
calls; a stub answering 2, "posed", or 0 for the shooter's own body, as
recompute_damage_collision_bones 0x2DA5B0 does), the players (their place,
world core, spawn time, alive, character controller's m_last_pos +50h and
position +0B0h, hit model +498h -> +12Ch), the world core (the places,
the active mask, its time +18FC0h), the bullet (its owner, the player's
+110h; its manager -> the physics world; its time +60h) and
check_collision's frame (origin, direction, length, the flight's three
times).

Checked, each case's result (the 28h bytes check_collision then reads),
registers and frame, and every byte of the made-up world after the run:
- a still target the ray meets: both exes the same, byte for byte; with a
  moving player elsewhere in the world too; with a moving player near the
  ray (the patch then traces the level again and tests every body near it,
  its own way): still byte for byte the original's;
- a target moving across the ray at 5 m/s that the original misses (it
  tests him where the step left him): the patch hits him where he stood at
  the crossing ms, at the point of the ray on his sphere there;
- a wall in front of him: both hit the wall alike; a wall behind him: the
  original the wall, the patch him;
- the shooter's own body moving on the ray: neither hits it;
- a player spawned in the step, or dead: never put back (the original's);
- a step the world took in parts (20 ms): put back by its part's whole
  move, no further;
- a move along the game's +z (the controller's positions are Bullet's,
  z negated): put back behind his step's end, not ahead of it; a diagonal
  move (x and z): put back on both axes;
- the world's bytes (bodies, transforms, proxies, shapes, players, the
  core) are the same after the run as before, in both exes: nothing is
  moved; the result is the patch's only write.
"""
import math
import struct
import sys

from unicorn import Uc, UC_ARCH_X86, UC_HOOK_BLOCK, UC_HOOK_CODE, UC_MODE_32, UC_PROT_ALL
from unicorn.x86_const import (UC_X86_REG_EAX, UC_X86_REG_EBP, UC_X86_REG_EBX, UC_X86_REG_ECX, UC_X86_REG_EDI,
                               UC_X86_REG_EDX, UC_X86_REG_EFLAGS, UC_X86_REG_EIP, UC_X86_REG_ESI, UC_X86_REG_ESP)

import patch_026g as base

START, STOP, SITE = 0x32D5E5, 0x32D631, 0x32D627
FROM_VOSTOK = 0x74470
PHYSICS_VTABLE, SPHERE_VTABLE, ANIMATED_BODY_VTABLE = 0x9E2EBC, 0x9E2FCC, 0x9E2AF4
COLLISION_WORLD_RAY_TEST = 0xA33A0
THREAD_SLOT, QPC_SLOT, QPF_SLOT = 0x870118, 0x870158, 0x870150

HEAP, HEAP_SIZE = 0x40000000, 0x00400000
STUBS, STACK = 0x48000000, 0x48200000
RET = STUBS + 0xF00                              # a return address: the stop of a function run
# made-up memory
PW, CW, CW_VT, BP, BP_VT, LIST = (HEAP + 0x100 * i for i in range(6))
BULLET, MANAGER, TIMES, MATRIX = HEAP + 0x1000, HEAP + 0x1200, HEAP + 0x1400, HEAP + 0x1500
CORE = HEAP + 0x10000                            # +18458h places .. +18FD8h mask: 0x19000 bytes
PLACES = HEAP + 0x40000
OBJECTS = HEAP + 0x50000                         # 0x1000 each: object, proxy, shape, game object, hit model
PLAYERS = HEAP + 0x80000                         # 0x1000 each, +0x800 the controller and its holder
WORLD_END = HEAP + 0xA0000
G = 1050                                         # the step's end (ms)
BOOST_POSED, BOOST_SELF = STUBS + 0x100, STUBS + 0x110
BOOST_TABLE_POSED, BOOST_TABLE_SELF = STUBS + 0x120, STUBS + 0x130
TRAMPOLINE = STUBS + 0x200                       # fld dword [length]; jmp START
LENGTH_AT = STUBS + 0x240

# player fields (fields_026g.tsv)
REFS, PLACE, CORE_FIELD, SPAWNED, ALIVE, CONTROLLER, HIT_MODEL = 0xD0, 0x114, 0x120, 0x328, 0x33C, 0x494, 0x498
INSERTED, TRANSFORM = 0x33F, 0x40C

# patch 324 (confirmed_view): its sites, run alone, each to past its span
TICKED, TICKED_PAST = 0x2D1E6D, 0x2D1E73           # atomic_tick's end: ECX the core, EDI the time
SAVE, SAVE_PAST = 0x2DB47E, 0x2DB483               # carry.save: EBX the player, EDI the writer; EBP the frame
LOAD, LOAD_PAST = 0x2DBAB5, 0x2DBABC               # carry.load: EBX the player, ESI the reader
OPTIONS_SITE, OPTIONS_PAST = 0x27B92D, 0x27B932    # static_info.options_read: ESI the options, EBP-2Ch the reader
WRITE_U8 = 0x1F3DE0                                # the game's byte writer (EAX &value; ret 14h): recorded
KIT_LISTS, NODES = HEAP + 0x100000, HEAP + 0x110000  # core+89D8h: 480h a place; the nodes, 40h each
SCRATCH, OPTIONS = HEAP + 0x120000, HEAP + 0x200000
BLOCK = 1 + 73                                     # the tag 57h and rewind::Record, first of the chain's bytes


def f32(x):
    return struct.unpack("<f", struct.pack("<f", x))[0]


class World:
    """The made-up world in one Unicorn, the exe's sections mapped."""

    def __init__(self, data):
        self.emu = emu = Uc(UC_ARCH_X86, UC_MODE_32)
        for _, rva, vsize, raw, rsize, _ in base.Headers(data).sections(data):
            start = base.IMAGE_BASE + rva
            emu.mem_map(start, (max(vsize, rsize) + 0xFFF) & ~0xFFF, UC_PROT_ALL)
            emu.mem_write(start, bytes(data[raw:raw + min(rsize, vsize or rsize)]))
        emu.mem_map(HEAP, HEAP_SIZE, UC_PROT_ALL)
        emu.mem_map(STUBS, 0x100000, UC_PROT_ALL)
        emu.mem_map(STACK - 0x100000, 0x100000, UC_PROT_ALL)
        # the broadphase's rayTest (thiscall: from, to, the ray callback,
        # aabb min, max; ret 14h): process (its vtable +4) for each object
        loop = bytes([0x8B, 0x06, 0x85, 0xC0, 0x74, 0x0D, 0x50, 0x8B, 0xCB, 0x8B, 0x11, 0xFF, 0x52, 0x04,
                      0x83, 0xC6, 0x04, 0xEB, 0xED])
        stub = bytes([0x53, 0x56, 0x8B, 0x5C, 0x24, 0x14, 0xBE]) + struct.pack("<I", LIST) + loop \
            + bytes([0x5E, 0x5B, 0xC2, 0x14, 0x00])
        emu.mem_write(STUBS, stub)
        self.u32(BP, BP_VT)
        self.u32(BP_VT + 0x14, STUBS)
        self.u32(CW, CW_VT)
        self.u32(CW_VT + 0x18, COLLISION_WORLD_RAY_TEST)
        self.u32(CW + 0x4C, BP)
        self.u32(PW, PHYSICS_VTABLE)
        self.u32(PW + 0x3C, CW)
        # a hit model's delegate (boost::function: [+0]&~1 its table, +4 the
        # invoker, cdecl): 2 "posed", 0 the shooter's own
        emu.mem_write(BOOST_POSED, b"\xB8\x02\x00\x00\x00\xC3")
        emu.mem_write(BOOST_SELF, b"\x31\xC0\xC3")
        self.u32(BOOST_TABLE_POSED + 4, BOOST_POSED)
        self.u32(BOOST_TABLE_SELF + 4, BOOST_SELF)
        # the other hooks at the site (the ragdoll's, the lamps') take a lock:
        # GetCurrentThreadId (one thread, id 1); QueryPerformanceCounter and
        # -Frequency (stdcall 4: nothing)
        emu.mem_write(THREAD_SLOT, struct.pack("<I", STUBS + 0x80))
        emu.mem_write(STUBS + 0x80, b"\xB8\x01\x00\x00\x00\xC3")
        for slot in (QPC_SLOT, QPF_SLOT):
            emu.mem_write(slot, struct.pack("<I", STUBS + 0x90))
        emu.mem_write(STUBS + 0x90, b"\xC2\x04\x00")
        emu.mem_write(TRAMPOLINE, b"\xD9\x05" + struct.pack("<I", LENGTH_AT) + b"\xE9"
                      + struct.pack("<i", START - (TRAMPOLINE + 11)))
        # the core: twenty places, none active yet
        self.u32(CORE + 0x18458, PLACES)
        self.u32(CORE + 0x1845C, PLACES + 20 * 0x30)
        self.u32(MANAGER + 0x98, PW)
        self.u32(CORE + 0x89D8, KIT_LISTS)
        self.objects, self.players, self.nodes, self.written = 0, 0, 0, bytearray()
        emu.hook_add(UC_HOOK_CODE, self.write_u8, begin=WRITE_U8, end=WRITE_U8)

    def write_u8(self, emu, *_):
        sp = emu.reg_read(UC_X86_REG_ESP)
        self.written += emu.mem_read(emu.reg_read(UC_X86_REG_EAX), 1)
        emu.reg_write(UC_X86_REG_EIP, self.u32(sp))
        emu.reg_write(UC_X86_REG_ESP, sp + 4 + 0x14)

    # -- memory -----------------------------------------------------------
    def u32(self, at, value=None):
        if value is None:
            return struct.unpack("<I", self.emu.mem_read(at, 4))[0]
        self.emu.mem_write(at, struct.pack("<I", value & 0xFFFFFFFF))

    def floats(self, at, values=None, count=3):
        if values is None:
            return list(struct.unpack(f"<{count}f", self.emu.mem_read(at, 4 * count)))
        self.emu.mem_write(at, struct.pack(f"<{len(values)}f", *values))

    def call(self, va, regs):
        esp = STACK - 0x2000
        self.u32(esp, RET)
        self.emu.reg_write(UC_X86_REG_ESP, esp)
        for reg, value in regs.items():
            self.emu.reg_write(reg, value)
        self.emu.emu_start(va, RET, count=1_000_000)

    # -- the world --------------------------------------------------------
    def body(self, position, radius, group, mask, boost=None, user=None):
        """A collision object with a sphere at `position` (game frame); its
        game object a hit model's (with `boost`, its delegate) or `user`."""
        at = OBJECTS + 0x1000 * self.objects
        self.objects += 1
        obj, proxy, shape, game, model = at, at + 0x200, at + 0x300, at + 0x400, at + 0x600
        # the transform, by the game's own from_vostok (EDX a game matrix, ECX out)
        self.floats(MATRIX, [1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, *position, 1])
        self.call(FROM_VOSTOK, {UC_X86_REG_ECX: obj + 0x10, UC_X86_REG_EDX: MATRIX})
        self.u32(obj + 0xC8, proxy)
        self.u32(obj + 0xCC, shape)
        self.u32(obj + 0xD4, shape)
        self.u32(proxy, obj)
        self.emu.mem_write(proxy + 4, struct.pack("<HH", group, mask))
        # btSphereShape(radius) as Bullet 2.78 lays it out (rayTestSingle's
        # own point shape at 0xA033B: vtable, type 8, user 0, scaling 1)
        self.u32(shape, SPHERE_VTABLE)
        self.u32(shape + 4, 8)
        self.floats(shape + 0x10, [1, 1, 1, 0])
        self.floats(shape + 0x20, [radius, 0, 0, 0])
        self.floats(shape + 0x30, [radius])
        if boost is not None:
            self.u32(game, ANIMATED_BODY_VTABLE)
            self.u32(game + 0x10, boost)
            self.u32(game + 0x30, obj)
            self.emu.mem_write(game + 0x38, struct.pack("<H", 10))
            self.u32(model + 0x12C, game)
        else:
            self.u32(game, user)                         # the game object's vtable
        self.u32(obj + 0xF8, game)
        self.u32(LIST + 4 * (self.objects - 1), proxy)
        self.u32(LIST + 4 * self.objects, 0)
        return {"object": obj, "game": game, "model": model}

    def player(self, place, root, moved=(0, 0, 0), spawned=0, alive=True, own=False, radius=0.3):
        """A player at `place` whose hit model is a sphere around his root
        (game frame), his controller's last step `moved` (to the root, game
        frame)."""
        p = PLAYERS + 0x1000 * self.players
        self.players += 1
        body = self.body(root, radius, 0x40, 0x11, BOOST_TABLE_SELF if own else BOOST_TABLE_POSED)
        self.u32(p + REFS, 3)
        self.emu.mem_write(p + PLACE, bytes([place]))
        self.u32(p + CORE_FIELD, CORE)
        self.u32(p + SPAWNED, spawned)
        self.emu.mem_write(p + ALIVE, bytes([1 if alive else 0]))
        self.emu.mem_write(p + INSERTED, b"\x01")
        self.feet(p, root)
        holder, controller = p + 0x800, p + 0x900
        self.u32(p + CONTROLLER, holder)
        self.u32(holder, controller)
        # the controller is Bullet's: its positions in Bullet's frame (z the
        # game's -z, get_transform 0x7F5C0 and from_bullet 0x74620), the
        # capsule's centre at any height (set_transform 0x7F6D0's offset)
        centre = [root[0], root[1] + 0.8, -root[2]]
        self.floats(controller + 0xB0, centre)
        self.floats(controller + 0x50, [c - m for c, m in zip(centre, (moved[0], moved[1], -moved[2]))])
        self.u32(p + HIT_MODEL, body["model"])
        self.u32(PLACES + 0x30 * place, p)
        self.u32(CORE + 0x18FD8, self.u32(CORE + 0x18FD8) | 1 << place)
        return {**body, "player": p}

    def feet(self, p, at):
        """The player's simulated transform (+40Ch): upright, his feet (its place, +43Ch) at `at`."""
        self.floats(p + TRANSFORM, [1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, *at, 1])

    def declare(self, place, time, value):
        """A kit choice of `place` at `time` (its byte `value`), the newest of its list (core+89D8h)."""
        node, places = NODES + 0x40 * self.nodes, KIT_LISTS + 0x480 * place
        self.nodes += 1
        newest = self.u32(places + 8)
        self.u32(node + 4, newest)
        self.emu.mem_write(node + 8, bytes([value]))
        self.u32(node + 0x20, time)
        if newest:
            self.u32(newest, node)
        else:
            self.u32(places + 4, node)
        self.u32(places + 8, node)

    def region(self, start, stop, regs):
        """The build's code from `start` (a hook's site) to `stop` (past its span)."""
        for reg, value in regs.items():
            self.emu.reg_write(reg, value)
        if UC_X86_REG_ESP not in regs:
            self.emu.reg_write(UC_X86_REG_ESP, STACK - 0x3000)
        self.emu.emu_start(start, stop, count=5_000_000)
        assert self.emu.reg_read(UC_X86_REG_EIP) == stop, hex(self.emu.reg_read(UC_X86_REG_EIP))

    def tick(self, time):
        """atomic_tick's end at `time`: patch 324's rings and declared ages."""
        self.region(TICKED, TICKED_PAST, {UC_X86_REG_ECX: CORE, UC_X86_REG_EDI: time})

    def options(self, entries):
        """A match's options read with srp's block `entries` (none: no block): the site's whole chain."""
        block = b"SRPX" + entries if entries is not None else b""
        self.emu.mem_write(OPTIONS, bytes(0x58000))
        self.emu.mem_write(SCRATCH, block)
        ebp = STACK - 0x2800
        for i, value in enumerate((SCRATCH, SCRATCH, len(block))):
            self.u32(ebp - 0x2C + 4 * i, value)
        self.u32(SCRATCH + 0x800, SCRATCH + 0x900)          # EDI: a world with a vtable
        self.region(OPTIONS_SITE, OPTIONS_PAST, {UC_X86_REG_ESI: OPTIONS, UC_X86_REG_EBP: ebp,
                                                 UC_X86_REG_EDI: SCRATCH + 0x800})

    def save(self, player):
        """base_player::serialize's end for `player`: the bytes the site's chain writes."""
        self.written = bytearray()
        ebp = STACK - 0x2800
        self.region(SAVE, SAVE_PAST, {UC_X86_REG_EBX: player["player"], UC_X86_REG_EDI: 0x5A5A0000,
                                      UC_X86_REG_EBP: ebp, UC_X86_REG_ESP: ebp - 0x20})
        return bytes(self.written)

    def load(self, player, state):
        """base_player::deserialize's end for `player`, `state` what its chain reads: the bytes left unread."""
        at = SCRATCH + 0x1000
        self.emu.mem_write(at, state)
        reader = SCRATCH + 0xF00
        for n, value in enumerate((at, at, len(state))):
            self.u32(reader + 4 * n, value)
        self.region(LOAD, LOAD_PAST, {UC_X86_REG_EBX: player["player"], UC_X86_REG_ESI: reader})
        return at + len(state) - self.u32(reader + 4)

    def wall(self, position, radius):
        return self.body(position, radius, 0x08, 0x10, user=0x12340000)    # a vtable no hit model has

    def shoot(self, origin, direction, length, flight, shooter, step_from=G - 50, fired=G - 50):
        """check_collision's ray test from 0x32D5E5 to 0x32D631: the
        result (28h bytes), the registers, the frame, the world's bytes
        before and after."""
        emu = self.emu
        self.u32(BULLET + 8, shooter + 0x110)
        self.u32(BULLET + 0x44, MANAGER)
        self.u32(BULLET + 0x5C, fired)
        self.u32(BULLET + 0x60, G)
        self.u32(CORE + 0x18FC0, step_from)
        self.floats(TIMES, list(flight))
        self.floats(LENGTH_AT, [length])
        esp = STACK - 0x1000
        frame = bytearray(0xC0)
        struct.pack_into("<f", frame, 0x14, length)
        struct.pack_into("<3f", frame, 0x20, *direction)
        struct.pack_into("<3f", frame, 0x90, *origin)
        struct.pack_into("<3I", frame, 0x9C, TIMES, TIMES + 4, TIMES + 8)
        emu.mem_write(esp, bytes(frame))
        emu.reg_write(UC_X86_REG_ESP, esp)
        regs = {UC_X86_REG_EBP: PW, UC_X86_REG_EDI: BULLET, UC_X86_REG_EAX: 0xA1, UC_X86_REG_ECX: 0xC1,
                UC_X86_REG_EDX: 0xD1, UC_X86_REG_EBX: 0xB1, UC_X86_REG_ESI: 0x51}
        for reg, value in regs.items():
            emu.reg_write(reg, value)
        before = bytes(emu.mem_read(HEAP, WORLD_END - HEAP))
        trail = []
        hook = emu.hook_add(UC_HOOK_BLOCK, lambda _e, address, *_: trail.append(address))
        try:
            emu.emu_start(TRAMPOLINE, STOP, count=20_000_000)
        except Exception as error:
            sys.exit(f"FAIL: {error} at {emu.reg_read(UC_X86_REG_EIP):#x}; the last blocks "
                     + " ".join(f"{a:#x}" for a in trail[-16:]))
        emu.hook_del(hook)
        assert emu.reg_read(UC_X86_REG_EIP) == STOP
        assert emu.reg_read(UC_X86_REG_ESP) == esp, "the stack is balanced"
        after = bytes(emu.mem_read(HEAP, WORLD_END - HEAP))
        out = {r: emu.reg_read(r) for r in (UC_X86_REG_EAX, UC_X86_REG_EBX, UC_X86_REG_ECX, UC_X86_REG_EDX,
                                             UC_X86_REG_ESI, UC_X86_REG_EDI, UC_X86_REG_EBP)}
        result = bytes(emu.mem_read(out[UC_X86_REG_EAX], 0x28))
        return {"result": result, "regs": out, "frame": bytes(emu.mem_read(esp, 0xC0)), "same": before == after}


def hit(shot):
    r = shot["result"]
    point = struct.unpack_from("<3f", r, 0)
    fraction, = struct.unpack_from("<f", r, 0xC)
    normal = struct.unpack_from("<3f", r, 0x10)
    obj, part = struct.unpack_from("<II", r, 0x1C)
    return {"point": point, "fraction": fraction, "normal": normal, "object": obj, "part": part, "kind": r[0x24]}


FAILED = []


def check(ok, what):
    print(("ok: " if ok else "FAIL: ") + what)
    if not ok:
        FAILED.append(what)


def scene(data, build):
    world = World(data)
    return world, build(world)


def both(original, built, build, origin, direction, length, flight, step_from=G - 50):
    """The same scene and shot in the original exe and the patched one."""
    shots = []
    for data in (original, built):
        world, parts = scene(data, build)
        shots.append((world, parts, world.shoot(origin, direction, length, flight, parts["shooter"]["player"],
                                                step_from)))
    return shots


# the ray: from 10 m in front, along -z through x = -0.2, 1.2 m up; 35 m in a step (700 m/s)
ORIGIN, DIRECTION, LENGTH = (-0.2, 1.2, 10.0), (0.0, 0.0, -1.0), 35.0
WHOLE = (0.0, 0.05, 0.05)                        # fired at the step's start


def check_roster(data):
    """The places which own the bodies can change between any two bullet jobs."""
    w = World(data)
    shooter = w.player(5, (0.0, 0.0, 30.0), own=True)
    # The two moving targets are missed by the stock ray and both hit at the same
    # fraction by the subtick correction. Allocate the higher place first.
    body = lambda place: w.player(place, (0.25, 1.2, 0.0), moved=(0.25, 0.0, 0.0))
    higher, lower = body(19), body(3)
    original_place = PLACES + 3 * 0x30
    mask = w.u32(CORE + 0x18FD8)

    def expect(winner, note):
        shot = w.shoot(ORIGIN, DIRECTION, LENGTH, WHOLE, shooter["player"])
        check(hit(shot)["object"] == winner and shot["same"], note)

    expect(lower["game"], "equal fractions: lower place wins even when allocated second")
    w.u32(CORE + 0x18FD8, mask & ~(1 << 3))
    expect(higher["game"], "a departed place keeps its player but stops participating")
    w.u32(CORE + 0x1845C, PLACES + 19 * 0x30)
    expect(0, "the active bit past the vector end is ignored")
    w.u32(CORE + 0x1845C, PLACES + 20 * 0x30)
    w.u32(CORE + 0x18FD8, mask)
    w.emu.mem_write(original_place + 0xC, bytes([2]))
    expect(higher["game"], "an active place with no player in its current kit is skipped")
    replacement = body(3)
    w.u32(original_place + 8, replacement["player"])
    w.u32(original_place, lower["player"])
    expect(replacement["game"], "a replacement kit owns the new body on the next ray")

    # Relocate the place vector, as for a restored world. A stale view would still
    # select replacement from the old vector, or whichever kit it last looked up.
    restored = PLACES + 0x2000
    w.emu.mem_write(restored, bytes(w.emu.mem_read(PLACES, 20 * 0x30)))
    w.emu.mem_write(restored + 3 * 0x30 + 0xC, bytes([0]))
    w.u32(CORE + 0x18458, restored)
    w.u32(CORE + 0x1845C, restored + 20 * 0x30)
    expect(lower["game"], "a restored place vector and kit take effect on the next ray")


def check_turning_target(data):
    """Native two-child body at two times. Only the second sphere moves across the ray."""
    w = World(data)
    shooter = w.player(5, (0.0, 0.0, 30.0), own=True)
    target = w.player(0, (0.0, 0.0, 0.0), radius=0.1)
    player, obj = target["player"], target["object"]
    compound, children = HEAP + 0x90000, HEAP + 0x90200
    sphere = w.u32(obj + 0xCC)
    w.u32(obj + 0xCC, compound)
    w.u32(obj + 0xD4, compound)
    w.u32(compound + 4, 31)
    w.u32(compound + 0x10, 2)
    w.u32(compound + 0x18, children)
    for i, x in enumerate([-1.0, -0.2]):
        child = children + i * 0x50
        w.floats(child, [1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, x, 1.2, 0, 0])
        w.u32(child + 0x40, sphere)
    # Enter the real hook before the step. The fixture supplies computed child
    # poses in place of loading clips. The native convex cast, callback, part,
    # nearest-hit selection, and interpolation all run from the linked image.
    w.u32(player + 0x324, G - 50)
    w.emu.mem_write(player + 0x33F, bytes([1]))
    w.u32(player + 0x128, HEAP + 0x92000)
    w.u32(player + 0x408, HEAP + 0x93000)
    w.emu.mem_write(0x2DA5B0, bytes.fromhex("b802000000c20400"))
    esp = STACK - 0x2000
    w.u32(esp + 4, G)
    w.emu.reg_write(UC_X86_REG_ECX, player)
    w.emu.reg_write(UC_X86_REG_ESP, esp)
    w.emu.emu_start(0x2DAA60, 0x2DAA65, count=200000)
    assert w.emu.reg_read(UC_X86_REG_EIP) == 0x2DAA65
    w.floats(children + 0x50 + 0x30, [0.2])
    w.u32(player + 0x324, G)
    def publish():
        w.emu.reg_write(UC_X86_REG_EBX, player)
        w.emu.reg_write(UC_X86_REG_EBP, esp)
        w.emu.reg_write(UC_X86_REG_ESP, esp - 0x80)
        w.u32(esp + 0x10, 1)
        w.emu.emu_start(0x2D9564, 0x2D956A, count=200000)
        assert w.emu.reg_read(UC_X86_REG_EIP) == 0x2D956A
    publish()
    def shoot(x):
        shot = w.shoot((x, 1.2, 10.0), DIRECTION, 20.0, WHOLE, shooter["player"])
        assert shot["same"], "ray mutated world or child transforms"
        return hit(shot)
    centre = shoot(0.0)
    check(centre["object"] == target["game"] and centre["part"] == 1 and centre["kind"] == 1
          and abs(centre["point"][2] - 0.1) < 0.002 and centre["normal"][2] > 0.99,
          "planted character: crossing-time child 1 hit with its surface normal")
    check(shoot(0.2)["object"] == 0, "ending head position can be clear when the bullet crosses")
    check(shoot(-1.0)["part"] == 0, "other child keeps its own part")
    wall = w.wall((0.0, 1.2, 5.0), 0.3)
    check(shoot(0.0)["object"] == wall["game"], "wall in front of animated target wins")

    # Replay a 94-degree planted flick. Between ages 50 and 100 ms the body
    # follows the constant-speed portion, with the fast lead fully applied.
    # Orient the fixture relative to the starting heading. A small convex
    # child one metre from the pivot separates its arc from the chord.
    w.floats(wall["object"] + 0x40, [9.0, 1.2, -5.0, 0.0])
    w.floats(sphere + 0x20, [0.012])
    w.floats(sphere + 0x30, [0.012])
    w.emu.reg_write(UC_X86_REG_ESP, esp)
    w.emu.reg_write(UC_X86_REG_EDI, player)
    w.emu.reg_write(UC_X86_REG_EBP, esp + 0x80)
    w.u32(esp + 0x88, G - 100)
    w.u32(esp + 0x24, 0)
    angle = struct.pack("<e", math.radians(94))
    w.emu.mem_write(player + 0x32C, angle + bytes(2))
    w.emu.emu_start(0x2D877C, 0x2D8782, count=200000)
    assert w.emu.reg_read(UC_X86_REG_EIP) == 0x2D8782
    w.u32(player + 0x324, G - 50)
    w.floats(children + 0x50 + 0x30, [1.0, 1.2, 0.0, 0.0])
    w.u32(esp + 4, G)
    w.emu.reg_write(UC_X86_REG_ECX, player)
    w.emu.reg_write(UC_X86_REG_ESP, esp)
    w.emu.emu_start(0x2DAA60, 0x2DAA65, count=200000)
    w.u32(player + 0x324, G)
    turn = struct.unpack("<e", angle)[0] * 50 / (175 - 20)
    w.floats(children + 0x50 + 0x30, [math.cos(turn), 1.2, -math.sin(turn), 0.0])
    publish()
    check(shoot(math.cos(turn / 2))["part"] == 1 and shoot((1 + math.cos(turn)) / 2)["object"] == 0,
          "94-degree flick still follows the curved hit-target path in the next simulation step")


# -- patch 324: a trial match's target, tested where his shooter was shown him --
# A runner along +x at 5 m/s: at the step's end (G) at x = 0.55, 0.25 a step
# before (the ring's roots at G-50 .. G-200: 0.30, 0.05, -0.20, -0.45; the
# step's move 0.25). The ray crosses x = -0.2 35.7 ms before G: where the
# step left him he is 0.75 m off it, where patch 103 tests him (at the
# crossing) 0.57: both miss. In a trial match his shooter declared an age.
RUN_X = 0.55
CROSSED_MS = (0.05 - 0.05 * f32(10.0 / 35.0)) * 1000


def level(ms):
    """A kit choice's byte declaring the least level not younger than `ms` (rewind::Choice::age_byte)."""
    return 3 + -(-ms // 15)


def entry(cap, forward):
    """srp's entry of a trial match (rewind::View)."""
    return bytes([13, 2, cap, forward])


def path_back(ms, on, here, moved, roots):
    """How far back the patch tests a target `ms` before G, moved on by `on` ms (subtick_hits::tested_back):
    `here` his x at G, `moved` his move in the step, `roots` his ring's x at G-100, G-150, G-200 (those his)."""
    if ms <= 50:
        return moved * max(ms - on, 0.0) / 50
    knots = [(50, moved)] + [(50 * (k + 2), f32(here) - f32(x)) for k, x in enumerate(roots)]
    newer = knots[0]
    for older in knots[1:]:
        if ms <= older[0]:
            back = newer[1] + (older[1] - newer[1]) * (ms - newer[0]) / (older[0] - newer[0])
            return back - (older[1] - newer[1]) * on / (older[0] - newer[0])
        newer = older
    return newer[1]


def confirmed_view(original, built, shooter, stood, as_stood):
    print("patch 324 (confirmed_view): a trial match's target tested where his shooter was shown him")

    def scene(data, declared=None, declared_at=G - 1000, spawned=0, alive=True, options=None, ticks=True,
              here=RUN_X, moved=0.25, speed=0.25):
        """The target and the shooter (place 5); the target's ring stepped at G-200 .. G-50 (he came along +x
        at `speed` a step and moved `moved` in the last), the shooter's kit choice byte `declared`."""
        w = World(data)
        if options is not None:
            w.options(options)
        sh = shooter(w)
        target = w.player(0, (here, 1.2, 0.0), moved=(moved, 0.0, 0.0), spawned=spawned, alive=alive)
        if declared is not None:
            w.declare(5, declared_at, declared)
        if ticks:
            for k in (4, 3, 2, 1):
                w.feet(target["player"], (here - moved - speed * (k - 1), 1.2, 0.0))
                w.tick(G - 50 * k)
            w.feet(target["player"], (here, 1.2, 0.0))
        return w, sh, target

    def fire(w, sh, fired=G - 50):
        return w.shoot(ORIGIN, DIRECTION, LENGTH, WHOLE, sh["player"], fired=fired)

    def roots(here=RUN_X, moved=0.25, speed=0.25, life=0):
        return [here - moved - speed * k for k in (1, 2, 3) if G - 50 * (k + 1) > life]

    def at_back(ms, on=0.0, life=0):
        return stood((f32(RUN_X) - path_back(ms, on, RUN_X, 0.25, roots(life=life)), 1.2, 0.0))

    TRIAL = entry(150, 0)
    # -- a match without the entry: as without the patch --------------------
    plain = fire(*scene(built, ticks=False)[:2])
    check(hit(plain)["object"] == 0, "no entry, nothing stepped: patch 103 misses the runner")
    for what, options in (("no block", None), ("srp's block without the entry", bytes([2, 1, 1]))):
        w, sh, target = scene(built, level(90), options=options)
        shot = fire(w, sh)
        check(shot["result"] == plain["result"] and shot["regs"] == plain["regs"] and shot["frame"] == plain["frame"]
              and shot["same"], f"{what}, the ring's steps run and 90 declared: patch 103's result, registers and "
                                "frame, byte for byte")
        saved = w.save(target)
        check(saved[:1] != b"\x57" and saved == scene(built, ticks=False, options=options)[0].save(target),
              "  and his state's end is written as with nothing stepped: no block")

    # -- a trial match, nothing declared or 0: patch 103's test -------------
    for what, declared in (("no age declared", None), ("a declared 0", level(0))):
        w, sh, _ = scene(built, declared, options=TRIAL)
        shot = fire(w, sh)
        check(hit(shot) == hit(plain) and shot["same"], f"a trial match, {what}: patch 103's hit")

    # -- an age declared, no forward share: tested that much further back ---
    for age in (60, 90, 150):
        w, sh, target = scene(built, level(age), options=TRIAL)
        shot = fire(w, sh)
        ms = CROSSED_MS + age
        check(hit(shot)["object"] == target["game"] and as_stood(hit(shot), at_back(ms)) and shot["same"],
              f"declared {age} ms, forward 0: tested {ms:.1f} ms back, at x "
              f"{RUN_X - path_back(ms, 0.0, RUN_X, 0.25, roots()):.4f}: the original's hit of him standing there; "
              "nothing of the world moved")
    # the age in force when it was fired: a declaration at G-100, the shot fired at G-120
    w, sh, _ = scene(built, level(90), declared_at=G - 100, options=TRIAL)
    check(hit(fire(w, sh, fired=G - 120)) == hit(plain),
          "fired before the declaration's tick: the age before it (none), patch 103's hit")
    w, sh, target = scene(built, level(90), declared_at=G - 100, options=TRIAL)
    check(hit(fire(w, sh, fired=G - 90))["object"] == target["game"], "  fired after it: the declared age")
    # a declaration at a time off the grid is nobody's
    w, sh, _ = scene(built, level(90), declared_at=G - 1010, options=TRIAL)
    check(hit(fire(w, sh)) == hit(plain), "an age declared at a time off the grid: none in force")

    # -- the cap --------------------------------------------------------------
    for cap, entries in ((60, entry(60, 0)), (150, bytes([2, 1, 1]) + entry(150, 0))):
        w, sh, target = scene(built, level(150), options=entries)
        shot = fire(w, sh)
        ms = CROSSED_MS + cap
        check(hit(shot)["object"] == target["game"] and as_stood(hit(shot), at_back(ms)),
              f"150 declared, the match's cap {cap} (srp block {entries.hex()}): tested {ms:.1f} ms back")

    # -- the forward share ----------------------------------------------------
    # all of the age forward, a steady runner: where the bullet crossed him, as patch 103 (it misses him)
    w, sh, _ = scene(built, level(90), options=entry(150, 100))
    check(hit(fire(w, sh))["object"] == 0,
          "forward 100, a steady runner: tested where the bullet crossed him (missed, as by patch 103)")
    # half of it: 75 ms of an age of 150 back, and the crossing
    w, sh, target = scene(built, level(150), options=entry(150, 50))
    shot = fire(w, sh)
    ms = CROSSED_MS + 150
    check(hit(shot)["object"] == target["game"] and as_stood(hit(shot), at_back(ms, 75.0)),
          f"150 declared, forward 50: tested at x {RUN_X - path_back(ms, 75.0, RUN_X, 0.25, roots()):.4f}, half "
          "the age back")
    # a runner who stopped a step ago left of the ray (x -0.55, no move in the step): where he is, he is missed;
    # 90 ms ago he ran, so forward 100 shows him 7 cm past where he stopped, in the ray; forward 0 well behind
    stopped = dict(here=-0.55, moved=0.0, speed=0.25)
    for forward, on, met in ((100, 90.0, True), (0, 0.0, False)):
        w, sh, target = scene(built, level(90), options=entry(150, forward), **stopped)
        shot = fire(w, sh)
        x = -0.55 - path_back(CROSSED_MS + 90, on, -0.55, 0.0, roots(**stopped))
        ok = (hit(shot)["object"] == target["game"] and as_stood(hit(shot), stood((f32(x), 1.2, 0.0)))) if met \
            else hit(shot)["object"] == 0
        check(ok and shot["same"], f"a runner who stopped a step ago, forward {forward}: tested at x {x:.4f} "
                                   f"({'met: shown past where he stopped' if met else 'missed'})")

    # -- who is never put back past his life, or at all -------------------------
    w, sh, target = scene(built, level(150), spawned=G - 120, options=TRIAL)
    shot = fire(w, sh)
    check(hit(shot)["object"] == target["game"] and as_stood(hit(shot), at_back(200, life=G - 120)),
          "spawned at G-120, 150 declared: held at his life's first root (G-100), never his last life's")
    w, sh, _ = scene(built, level(150), spawned=G - 20, options=TRIAL)
    check(hit(fire(w, sh)) == hit(plain), "spawned in the step: not put back at all")
    dead_plain = fire(*scene(built, alive=False, ticks=False)[:2])
    w, sh, _ = scene(built, level(150), alive=False, options=TRIAL)
    check(hit(fire(w, sh)) == hit(dead_plain), "a dead target with an age declared: not put back")

    # -- the world: two games, and a late joiner ---------------------------------
    a, sha, ta = scene(built, level(90), options=TRIAL)
    b, shb, tb = scene(built, level(90), options=TRIAL)
    saved_a = {n: a.save(p) for n, p in (("target", ta), ("shooter", sha))}
    saved_b = {n: b.save(p) for n, p in (("target", tb), ("shooter", shb))}
    check(all(v[:1] == b"\x57" and len(v) >= BLOCK for v in saved_a.values()) and saved_a == saved_b,
          f"two games stepped from the same inputs save the same bytes, the block ({BLOCK}: 57h, the record) first")
    record = saved_a["target"][1:BLOCK]
    check(record[0] == 1 and record[1] == 0xF and saved_a["shooter"][1 + 66:1 + 69] == bytes([1, 0, 90]),
          "  the target's ring holds four roots, the shooter's age 90 is in force")
    # a late joiner: nothing stepped, the states loaded, then the same shot
    c, shc, tc = scene(built, ticks=False, options=TRIAL)
    left = [c.load(tc, saved_a["target"]), c.load(shc, saved_a["shooter"])]
    check(left == [0, 0] and {"target": c.save(tc), "shooter": c.save(shc)} == saved_a,
          "a late joiner that loads them leaves nothing unread and saves them byte for byte")
    shot_a, shot_c = fire(a, sha), fire(c, shc)
    check(shot_a["result"] == shot_c["result"] and hit(shot_a)["object"] == ta["game"],
          "  and computes the same hit as the games that played")
    a.tick(G)
    c.tick(G)
    check(a.save(ta) == c.save(tc) and a.save(sha) == c.save(shc), "  and the same bytes after the next step")


def main():
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    original = open(sys.argv[1], "rb").read()
    code = open(base.default_bin("section"), "rb").read()
    built, _ = base.build(original, "section", code, None, open(base.late_join_bin(), "rb").read())
    linked = base.arena()
    block = linked.blocks["patches.code"]
    hooks = [h for h in base.rust_hooks(original) if h[0] == SITE]
    va, old, symbol, opcode = hooks[0]
    target = linked.symbols[symbol]
    at = base.file_offset(va)
    jump = base.hook_bytes(target, va, old, 0, opcode)
    check(len(hooks) == 1 and opcode == 0xE9 and original[at:at + len(old)] == old
          and built[at:at + len(jump)] == jump and block.va <= target < block.va + block.size,
          f"{SITE:#x}: {old.hex()} in the original, `jmp {symbol}` (the site's chain) in the build")
    shooter = lambda w: w.player(5, (0.0, 0.0, 30.0), own=True)

    def stood(position, origin=ORIGIN, direction=DIRECTION):
        """The original's hit of a still target standing at `position` (the
        same objects, in the same order, as the cases')."""
        world = World(original)
        sh = shooter(world)
        world.player(0, position)
        return hit(world.shoot(origin, direction, LENGTH, WHOLE, sh["player"]))

    def as_stood(h, ref):
        """The same hit as the original's on him standing there (Bullet's GJK
        cast gives a sphere's point and normal to about 1e-3)."""
        return (h["object"] == ref["object"] != 0 and h["part"] == ref["part"] and h["kind"] == ref["kind"]
                and all(abs(a - b) < 1e-5 for a, b in zip(h["point"] + h["normal"], ref["point"] + ref["normal"]))
                and abs(h["fraction"] - ref["fraction"]) < 1e-6)

    def compare(name, build, flight=WHOLE, step_from=G - 50):
        (_, _, old), (_, _, new) = both(original, built, build, ORIGIN, DIRECTION, LENGTH, flight, step_from)
        check(old["result"] == new["result"] and old["regs"] == new["regs"] and old["frame"] == new["frame"]
              and old["same"] and new["same"], f"{name}: the original's result, registers and frame, byte for byte; "
                                               "the world untouched")
        return old, new

    # -- a still target --------------------------------------------------
    def still(w):
        return {"shooter": shooter(w), "target": w.player(0, (-0.1, 1.2, 0.0))}
    old, _ = compare("a still target the ray meets", still)
    check(hit(old)["object"] != 0, "  (the original hits him)")

    def still_and_far(w):
        parts = still(w)
        w.player(1, (40.0, 0.0, -50.0), moved=(0.25, 0.0, 0.0))
        return parts
    compare("a still target, a player moving far from the ray", still_and_far)

    def still_and_near(w):
        parts = still(w)
        w.player(1, (1.5, 0.0, -5.0), moved=(0.25, 0.0, 0.1))
        return parts
    compare("a still target, a player moving near the ray (the patch's own level trace and body tests)",
            still_and_near)

    # -- a moving target ------------------------------------------------
    # crossed at z = 0: 10 of the ray's 35 m, 14.3 ms into the step, 35.7 ms
    # before its end; he moved 25 cm along +x in the step (5 m/s): at its
    # end at x = 0.25 (0.45 m from the ray, his sphere 0.3: missed), at the
    # crossing 0.714 x 0.25 back, at x = 0.0714 (0.271 m: met)
    def moving(w):
        return {"shooter": shooter(w), "target": w.player(0, (0.25, 1.2, 0.0), moved=(0.25, 0.0, 0.0))}
    (_, _, old), (wn, parts, new) = both(original, built, moving, ORIGIN, DIRECTION, LENGTH, WHOLE)
    share = (0.05 - 0.05 * f32(10.0 / 35.0)) * 1000 / 50
    x = 0.25 - 0.25 * share
    dz = math.sqrt(0.3 ** 2 - (x - ORIGIN[0]) ** 2)
    expected = (ORIGIN[0], ORIGIN[1], dz)
    h = hit(new)
    check(hit(old)["object"] == 0, "a moving target: the original misses him (where the step left him)")
    normal = ((ORIGIN[0] - x) / 0.3, 0.0, dz / 0.3)
    check(h["object"] == parts["target"]["game"] and h["kind"] == 1 and h["part"] == 0
          and all(abs(a - b) < 1e-3 for a, b in zip(h["point"], expected))
          and all(abs(a - b) < 0.02 for a, b in zip(h["normal"], normal)),
          f"  the patch hits him where he stood at the crossing: {[round(v, 4) for v in h['point']]}, normal "
          f"{[round(v, 4) for v in h['normal']]} (the sphere at x = {x:.4f}: {[round(v, 4) for v in expected]}, "
          f"{[round(v, 4) for v in normal]}), fraction {h['fraction']:.5f}")
    check(as_stood(h, stood((x, 1.2, 0.0))), "  the original's own hit of him standing still there")
    check(new["same"] and old["same"], "  the world untouched: the body is tested at a copy of its transform")
    # the frame: ray_test's result at ESP+60h and check_collision's copy at +38h aside
    check(new["regs"] == old["regs"] and new["frame"][:0x38] == old["frame"][:0x38]
          and new["frame"][0x88:] == old["frame"][0x88:],
          "  the registers and the frame the original's (the result and its copy aside)")

    # -- walls ----------------------------------------------------------
    def wall_in_front(w):
        parts = moving(w)
        w.wall((-0.2, 1.2, 5.0), 0.5)
        return parts
    old, new = compare("a moving target behind a wall: the wall, in both", wall_in_front)
    check(hit(old)["object"] != 0, "  (the wall is hit)")

    def wall_behind(w):
        parts = moving(w)
        parts["wall"] = w.wall((-0.2, 1.2, -5.0), 0.5)
        return parts
    (_, _, old), (_, parts, new) = both(original, built, wall_behind, ORIGIN, DIRECTION, LENGTH, WHOLE)
    check(hit(old)["object"] == parts["wall"]["game"] and hit(new)["object"] == parts["target"]["game"],
          "a wall behind the moving target: the original the wall, the patch him")

    # -- who is never put back --------------------------------------------
    def own(w):
        return {"shooter": w.player(0, (0.25, 1.2, 0.0), moved=(0.25, 0.0, 0.0), own=True)}
    old, new = compare("the shooter's own body moving across the ray: never hit", own)
    check(hit(new)["object"] == 0, "  (nothing hit)")

    def spawned(w):
        return {"shooter": shooter(w), "target": w.player(0, (0.25, 1.2, 0.0), moved=(0.25, 0.0, 0.0),
                                                          spawned=G - 10)}
    compare("a target spawned in the step: not put back", spawned)

    def dead(w):
        return {"shooter": shooter(w), "target": w.player(0, (0.25, 1.2, 0.0), moved=(0.25, 0.0, 0.0),
                                                          alive=False)}
    compare("a dead target: not put back", dead)

    # -- a step in parts --------------------------------------------------
    # the world stepped 1030 -> 1050 last (an off-grid input at 1030); he
    # moved 0.2 m in it, at its end at x = 0.15 (0.35 m from the ray:
    # missed); crossed 35.7 ms before the end, before the part began: back
    # by the part's whole move, at x = -0.05 (on the ray), no further
    def split(w):
        return {"shooter": shooter(w), "target": w.player(0, (0.15, 1.2, 0.0), moved=(0.2, 0.0, 0.0))}
    (_, _, old), (_, parts, new) = both(original, built, split, ORIGIN, DIRECTION, LENGTH, WHOLE, step_from=G - 20)
    dz = math.sqrt(0.3 ** 2 - (-0.05 - ORIGIN[0]) ** 2)
    check(hit(old)["object"] == 0 and hit(new)["object"] == parts["target"]["game"]
          and abs(hit(new)["point"][2] - dz) < 2e-3 and as_stood(hit(new), stood((f32(0.15) - f32(0.2), 1.2, 0.0))),
          f"a step in parts (20 ms): back by the part's move, no further (hit at z {hit(new)['point'][2]:.4f}, "
          f"the sphere at x = -0.05: {dz:.4f})")

    # -- along z (the frame's sign) --------------------------------------
    # the controller's move is Bullet's (z the game's -z): a move along the
    # game's +z is put back along its -z, behind where the step left him.
    # A ray along +x through z = 0.2: he moved 25 cm along +z, at its end at
    # z = 0.55 (0.35 m off: missed), at the crossing (x = 0, 10 m in) back
    # at z = 0.3714 (0.17 m: met); put ahead instead, at z = 0.7286 (0.53 m),
    # he is missed
    def along_z(w):
        return {"shooter": shooter(w), "target": w.player(0, (0.0, 1.2, 0.55), moved=(0.0, 0.0, 0.25))}
    (_, _, old), (_, parts, new) = both(original, built, along_z, (-10.0, 1.2, 0.2), (1.0, 0.0, 0.0), LENGTH, WHOLE)
    z = 0.55 - 0.25 * share
    dx = math.sqrt(0.3 ** 2 - (z - 0.2) ** 2)
    check(hit(old)["object"] == 0 and hit(new)["object"] == parts["target"]["game"]
          and abs(hit(new)["point"][0] + dx) < 2e-3 and abs(hit(new)["point"][2] - 0.2) < 1e-5
          and as_stood(hit(new), stood((0.0, 1.2, z), (-10.0, 1.2, 0.2), (1.0, 0.0, 0.0))),
          f"a move along the game's +z: put back behind his step's end, at z = {z:.4f} (end - share x move): "
          f"hit at {[round(v, 4) for v in hit(new)['point']]}")

    # a diagonal move, 25 cm along +x and 25 cm along -z, the default ray
    # (along -z through x = -0.2): at the step's end at (0.25, 0.25) (0.45 m
    # off: missed); crossed at z = 0.25 (9.75 m in), back by the share of
    # that crossing: on both axes end - share x move
    def diagonal(w):
        return {"shooter": shooter(w), "target": w.player(0, (0.25, 1.2, 0.25), moved=(0.25, 0.0, -0.25))}
    (_, _, old), (_, parts, new) = both(original, built, diagonal, ORIGIN, DIRECTION, LENGTH, WHOLE)
    crossed = (0.05 - 0.05 * f32(9.75 / 35.0)) * 1000 / 50
    at = (0.25 - 0.25 * crossed, 1.2, 0.25 + 0.25 * crossed)
    check(hit(old)["object"] == 0 and hit(new)["object"] == parts["target"]["game"]
          and as_stood(hit(new), stood(at)),
          f"a diagonal move (x and z): put back on both, at {[round(v, 4) for v in at]}: hit at "
          f"{[round(v, 4) for v in hit(new)['point']]}")

    check_turning_target(built)
    check_roster(built)
    confirmed_view(original, built, shooter, stood, as_stood)
    if FAILED:
        sys.exit(f"{len(FAILED)} failed")
    print("all checks passed")


if __name__ == "__main__":
    main()
