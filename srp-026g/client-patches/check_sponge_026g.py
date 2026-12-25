#!/usr/bin/env python3
"""Check Sponge from its cook to a contact burst, cloud and world reload in Unicorn.

Pass the stock executable and --pack <sponge-12>. The linked client runs against
fixture inventories, players, physics callbacks and damage zones.
"""
import argparse
import collections
import math
import os
import struct
import sys

from unicorn import Uc, UcError, UC_ARCH_X86, UC_MODE_32, UC_PROT_ALL, UC_HOOK_CODE
from unicorn.x86_const import UC_X86_REG_EAX, UC_X86_REG_ECX, UC_X86_REG_EDX, UC_X86_REG_EBX, \
    UC_X86_REG_ESP, UC_X86_REG_EBP, UC_X86_REG_ESI, UC_X86_REG_EDI, UC_X86_REG_EIP, UC_X86_REG_XMM0

import patch_026g as base

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, "..", "scripts", "research-mode"))
import bcw  # noqa: E402

# The arena's link (link_026g.py): the patch's generated vtable copies and
# callback entries (globals of patches.code), and a static of
# vostok::sponge the cases read (locals: found by their names' v0 mangling).
ARENA = base.arena()


def local(name):
    """the VA of the one symbol of the link whose name ends in `name` (a static's)"""
    found = {va for symbol, va, *_ in ARENA.every if symbol.endswith(f"{len(name)}{name}")}
    if len(found) != 1:
        sys.exit(f"check_sponge_026g: the link has {len(found)} symbols {name}")
    return found.pop()


SYMBOLS = {"sp_vtable": ARENA.symbols["sponge_artefact_vtable"],
           "sp_drawable_vtable": ARENA.symbols["sponge_drawable_vtable"],
           "sp_inflictor_vtable": ARENA.symbols["sponge_inflictor_vtable"],
           "sp_contact": ARENA.symbols["sponge_on_contact"], "sp_loaded": ARENA.symbols["sponge_on_loaded"]}
# vostok::sponge's ZONE_HIT (repr C, u32): 0 idle, 1 a sponge's zone ticking, 2 EBX lent; then {zone,
# instigator, inflictor, item, charge (f32)}
ZONE_HIT = local("ZONE_HIT")
def zone_hit(r):
    """what the zone hit hooks name now: (zone, instigator, inflictor, item), zeros when idle"""
    return tuple(r.read(ZONE_HIT + 4 + 4 * i) for i in range(4)) if r.read(ZONE_HIT) in (1, 2) else (0, 0, 0, 0)


def set_zone_hit(r, values, charge=1.0):
    """a sponge's zone ticking naming `values` (zone, instigator, inflictor, item), or idle for ()"""
    r.word(ZONE_HIT, 1 if values else 0)
    r.float(ZONE_HIT + 20, charge)
    for i in range(4):
        r.word(ZONE_HIT + 4 + 4 * i, values[i] if values else 0)


def pull_pin(r, sponge, time):
    """the pin of a throw state holding `sponge`: the pull substate's site (0x3103C9..0x3103E3)"""
    state, sub = r.allocate(0x200), r.allocate(0x200)
    r.word(state, 0xA1C1B0)
    r.word(state + 0x17C, sponge)
    r.emu.mem_write(state + 0x180, b"\xFF")
    r.word(sub + 0x138, state)
    return r.span(0x3103C9, 0x3103E3, {UC_X86_REG_ESI: sub, UC_X86_REG_EAX: time, UC_X86_REG_EDI: 0})
# the content pack (release/content.tsv sponge@12), in the main checkout's private folder
PACK = os.path.join(HERE, "..", "..", "..", "skhid-srp", "private", "content-packs", "sponge-12")
HEAP, STACK, FAKE, CORE, CONFIG = 0x30000000, 0x21000000, 0x22000000, 0x40000000, 0x50000000
STOP = FAKE + 0x10
NEVER = 0xFFFFFFFF
# skhid::sponge (fields_026g.tsv; its state the sponge crate's machine::State, repr C)
S_LOADING, S_PASSIVE, S_DURATION, S_POWER, S_SPLASH, S_NODE, S_LINKED = \
    0x360, 0x370, 0x3A4, 0x3AC, 0x3B0, 0x3F0, 0x418
S_STATE, S_BODY, S_TRANSFORM, S_ZONE, S_SIZE = 0x41C, 0x438, 0x440, 0x480, 0x8C8
S_CONTACT_FN = 0x6A8
S_GAS, GAS_STRIDE, GAS_COUNT = 0x6C8, 0x20, 16
REQUESTS = 4 + GAS_COUNT
assert S_SIZE == S_GAS + GAS_STRIDE * GAS_COUNT
SP_HELD, SP_IN_HAND, SP_IN_AIR, SP_CLOUD, SP_SPENT = range(5)
# the Sponge's game states (artefact_base +280h): armed and exploded, past patch 78's ground copy (6)
ARMED, EXPLODED = 7, 8
FIRST_WAITING, FIRST_SEEN = range(2)
CONTACT_ARMED, CONTACT_HIT = 1, 2                      # the stream's m_contact bits (waiting 1, seen 3, spent 0)
CONTACT_VTABLE = 0xA13FAC                              # grenade_core's contact boost::function (invoker 0x202300)
S_INFLICTOR = 0x68C                                    # its position at +10h (the game's getter 0x346480)
BIND_VTABLE = 0xA09374                                 # boost::function of a bound member (invoker 0x202300)
S_SOUNDS, S_EFFECTS, S_SOUND_LOCAL, S_EFFECT_LOCAL = 0x484, 0x488, 0x48C, 0x58C


def tag_of(r, o):
    return r.read(o + S_STATE)


def explode_of(r, o):
    """Only an active cloud carries a timestamp."""
    return r.read(o + S_STATE + 4) if tag_of(r, o) == SP_CLOUD else NEVER


def pin_of(r, o):
    return int(tag_of(r, o) in (SP_IN_HAND, SP_IN_AIR))


def contact_of(r, o):
    """m_contact as the stream has it"""
    if tag_of(r, o) not in (SP_IN_HAND, SP_IN_AIR):
        return 0
    return {FIRST_WAITING: CONTACT_ARMED, FIRST_SEEN: CONTACT_ARMED | CONTACT_HIT}[r.read(o + S_STATE + 0xC)]


def thrower_place_of(r, o):
    """m_zone_owner: the thrower's place, FFh for none"""
    offset = 8 if tag_of(r, o) == SP_CLOUD else 4
    if tag_of(r, o) in (SP_HELD, SP_SPENT) or r.read(o + S_STATE + offset) != 1:
        return 0xFF
    return r.read(o + S_STATE + offset + 4, 1)


def physics_of(r, o):
    return r.read(o + S_STATE + 0x14) if tag_of(r, o) == SP_IN_AIR else 0


def held_of(r, o):
    """a throw state holds it (m_throw_state_holds)"""
    tag = tag_of(r, o)
    if tag in (SP_IN_HAND, SP_IN_AIR):
        return r.read(o + S_STATE + 0x10)
    return {SP_CLOUD: r.read(o + S_STATE + 0x10), SP_SPENT: 1}.get(tag, 0)


def registered_of(r, o):
    """its contacts' callback in the physics world: in the air, exploding on contact"""
    return int(tag_of(r, o) == SP_IN_AIR)
# the game's
STATE_AT, INVENTORY, SLOT, COUNT, WORLD = 0x280, 0x250, 0x254, 0x260, 0x248
TOXIC = 4                                              # the toxic damage type (0x304370: 0x9257E0 ranged, blunt, slash, explosive, toxic)
FIRE = 6                                               # retail's "fire" (0x9257E0's seventh, after radiation)


def sponge_options():
    """The Sponge's artefact_sponge.options as the pack (sponge@12) makes it,
    but the pack's passive and description (0.28d0's here): 0.28d0's file
    with contact-only behavior and retail damage in 0.26g's keys, its cloud on
    every part's pool past any isolation (bcw: tuples are float vectors);
    --options compares it with the pack's."""
    curve = lambda k0, k1: {"key1": k1, "key0": k0}
    key = lambda lt, rt, pos: {"key_type": 3, "left_tangent": lt, "right_tangent": rt, "position": pos, "delta": 0}
    zero = (0.0, 0.0, 0.0)
    return {
        "parameters": {"weight": 0.10000000149011612},
        "ui_desc": {"combat_log_icon": 17, "text_descriptions": {"name": "st_artefact_sponge_name",
                                                                  "description": "st_artefact_spring_description"},
                    "icon": [22, 1], "props_list": {}},
        "object": {"particle_on_spawn": "fx/artifacts/pre_mochalka1", "model": "item/artefacts/artefact_sponge",
                   "sound_on_spawn": [257, "artefacts/artefact_appear_default"]},
        "data": {
            "pickup_hint": "st_sponge_pickup_hint",
            "active": {
                "damage_zone": {
                    "activated_sound_resource_id": 258, "damage_type": "fire",
                    "lib_guid": "4587e8ff-b988-4320-a34a-118731e8e87b", "rotation": zero, "max_armor_piercing": 10,
                    "effect_zones": [{"rotation": zero, "position": zero}],
                    "position": (-53.3129997253418, 0.6710000038146973, 100.65799713134766),
                    "max_hit": 0.1599999964237213, "interval_in_msec": 1000, "name": "damage_zone",
                    "idle_particle": "fx/artifacts/mochalka_explosion",
                    "speed_curve": curve(key((-1.0, 0.0), (3.3329999446868896, 1.0), (0.0, 1.0)),
                                         key((6.666999816894531, 1.0), (11.0, 0.0), (10.0, 1.0))),
                    "continuous_hit": True, "lib_name": "damage_zone", "tool_name": "misc", "type": "object",
                    "sound_zones": [{"position": zero}], "is_temporary": False,
                    "hit_parts_filter": ["body", "head", "left_hand", "right_hand", "left_leg", "right_leg"],
                    "pivot": zero,
                    "collision_geometries": [{
                        "collision_filter_group": 1, "filter_mask": 32, "rotation": zero, "filter_group": 1,
                        "position": zero, "mode": 0, "pivot": zero, "collision_filter_mask": 0,
                        "meshes": [{"rotation": zero, "position": (0.0, 1.0, 0.0), "type": 2,
                                    "scale": (5.5, 1.5, 5.5)}],
                        "full_name": "artefact_sponge_collision_geometry", "scale": (1.0, 1.0, 1.0)}],
                    "activated_sound": "artefacts/sponge_burst",
                    "hit_curve": curve(key((-0.10000000149011612, 0.0), (0.9330000281333923, 0.699999988079071),
                                           (0.8999999761581421, 1.0)),
                                       key((0.9670000076293945, 0.4000000059604645),
                                           (126.802001953125, 0.10000000149011612), (1.0, 0.10000000149011612))),
                    "game_object_type": "damage_zone", "layer": "default", "scale": (1.0, 1.0, 1.0)},
                "stopping_power": 0, "throw_power": 15, "splash_max_damage": 0.30000001192092896,
                "splash_min_damage": 0.30000001192092896, "duration_s": 15, "splash_damage_type": "fire",
                "splash_affected_bodies": [18], "stamina_damage": 0, "splash_radius": 10,
                "splash_pierce": 0.10000000149011612},
            "cooldown_sec": 0,
            "passive": {"regen_add": 0, "regen_mul": 1, "timeout_add": 0, "threshold_mul": 1, "timeout_mul": 1,
                        "threshold_add": 1.5},
            "type": 12, "amount": 1, "spawn_sec": 2, "effect": "artefact_spring",
            "activation_hint": "st_sponge_activation_hint"}}


def loaded(data, at):
    """The config as the game holds it: every offset of the file a pointer
    (check_research_026g.py's)."""
    out = bytearray(data)
    record = struct.Struct("<QQIHH")

    def fix(offset):
        payload, name, crc, kind, count = record.unpack_from(out, offset)
        if kind in (3, 4, 5, 6, 7, 8):
            payload = at + payload
        record.pack_into(out, offset, payload, at + name if name else 0, crc, kind, count)
        if kind in (3, 4):
            for i in range(count):
                fix(payload - at + 24 * i)
    fix(0)
    return bytes(out)


def f32(value):
    return struct.unpack("<f", struct.pack("<f", value))[0]


class Run:
    """An exe in Unicorn: its sections mapped, the heap, a stack, a page of
    made-up code (each stub an address of its own, answered in Python)."""

    def __init__(self, sections):
        self.emu = emu = Uc(UC_ARCH_X86, UC_MODE_32)
        for start, size, data in sections:
            emu.mem_map(start, (size + 0xFFF) & ~0xFFF, UC_PROT_ALL)
            emu.mem_write(start, data)
        for at, size in ((HEAP, 0x1000000), (STACK, 0x20000), (FAKE, 0x10000), (CORE, 0x20000), (CONFIG, 0x10000)):
            emu.mem_map(at, size, UC_PROT_ALL)
        self.heap, self.next_stub, self.stubs, self.calls = HEAP, FAKE + 0x100, {}, []
        emu.mem_write(FAKE, b"\xCC" * 0x10000)

    def word(self, at, value):
        self.emu.mem_write(at, struct.pack("<I", value & 0xFFFFFFFF))

    def float(self, at, value):
        self.emu.mem_write(at, struct.pack("<f", value))

    def floats(self, at, values):
        self.emu.mem_write(at, struct.pack(f"<{len(values)}f", *values))

    def read(self, at, size=4):
        return struct.unpack({1: "<B", 2: "<H", 4: "<I"}[size], self.emu.mem_read(at, size))[0]

    def readf(self, at, count=1):
        values = struct.unpack(f"<{count}f", self.emu.mem_read(at, 4 * count))
        return values[0] if count == 1 else list(values)

    def bytes(self, at, size):
        return bytes(self.emu.mem_read(at, size))

    def string(self, at):
        out = bytearray()
        while True:
            b = self.emu.mem_read(at + len(out), 1)[0]
            if not b:
                return out.decode("cp1251")
            out.append(b)

    def allocate(self, size, fill=0):
        at = self.heap
        self.heap += (size + 0xF) & ~0xF
        self.emu.mem_write(at, bytes([fill]) * size)
        return at

    def arg(self, i):
        return self.read(self.emu.reg_read(UC_X86_REG_ESP) + 4 + 4 * i)

    def ret(self, value, cleanup):
        emu = self.emu
        sp = emu.reg_read(UC_X86_REG_ESP)
        back = self.read(sp)
        emu.reg_write(UC_X86_REG_EAX, value & 0xFFFFFFFF)
        emu.reg_write(UC_X86_REG_ESP, sp + 4 + cleanup)
        emu.reg_write(UC_X86_REG_EIP, back)

    def stub(self, handler, cleanup=0, at=None, name=None):
        """`handler(run)` answers a call to `at` (a fresh address when none):
        it returns eax (None: 0) and the stub pops `cleanup`. A stub at an
        address another answers replaces it: one hook an address, so a call
        returns once (two hooks both returned, the second to what the caller
        had pushed under its arguments)."""
        if at is None:
            at = self.next_stub
            self.next_stub += 0x10
        hooked = at in self.stubs
        self.stubs[at] = (handler, cleanup, name)
        if hooked:
            return at

        def hook(emu, address, size, user):
            handler, cleanup, name = self.stubs[at]
            value = handler(self)
            self.calls.append((name or hex(at), address))
            if value is not False:
                self.ret(value or 0, cleanup)
        self.emu.hook_add(UC_HOOK_CODE, hook, begin=at, end=at)
        return at

    def vtable(self, slots):
        """A made-up vtable: {slot index: (handler, cleanup)}."""
        table = self.allocate(4 * (1 + max(slots)))
        for index, (handler, cleanup) in slots.items():
            self.word(table + 4 * index, self.stub(handler, cleanup, name=f"slot {index}"))
        return table

    def call(self, function, args=(), regs=None, until=STOP):
        emu = self.emu
        sp = STACK + 0x10000 - 4 * len(args) - 4
        self.word(sp, STOP)
        for i, value in enumerate(args):
            self.word(sp + 4 + 4 * i, value)
        emu.reg_write(UC_X86_REG_ESP, sp)
        for reg, value in (regs or {}).items():
            emu.reg_write(reg, value)
        self.start(function, until)
        return emu.reg_read(UC_X86_REG_EAX), emu.reg_read(UC_X86_REG_ESP) - sp - 4

    def start(self, function, until):
        if os.environ.get("SPONGE_TRACE") and not getattr(self, "traced", False):
            from unicorn import UC_HOOK_BLOCK
            self.trail = []
            self.emu.hook_add(UC_HOOK_BLOCK, lambda emu, address, size, user: (self.trail.append(address),
                                                                               len(self.trail) > int(os.environ.get("SPONGE_TRACE")) and self.trail.pop(0)))
            self.traced = True
        try:
            self.emu.emu_start(function, until, count=20_000_000)
        except Exception as error:
            regs = {name: self.emu.reg_read(reg) for name, reg in (
                ("eip", UC_X86_REG_EIP), ("eax", UC_X86_REG_EAX), ("ecx", UC_X86_REG_ECX), ("edx", UC_X86_REG_EDX),
                ("ebx", UC_X86_REG_EBX), ("esi", UC_X86_REG_ESI), ("edi", UC_X86_REG_EDI), ("esp", UC_X86_REG_ESP))}
            trail = " ".join(hex(a) for a in getattr(self, "trail", []))
            raise RuntimeError(f"{error} at " + " ".join(f"{k} {v:#x}" for k, v in regs.items())
                               + (f"; blocks {trail}" if trail else "")) from None

    def thiscall(self, function, this, *args):
        return self.call(function, args, {UC_X86_REG_ECX: this})

    def span(self, start, until, regs, stack=()):
        """The game's own code from `start` to `until` with esp at a frame
        of its own (`stack`: dwords at esp, esp+4, ...); (eip, esp moved by)."""
        emu = self.emu
        sp = STACK + 0x8000
        for i, value in enumerate(stack):
            self.word(sp + 4 * i, value)
        emu.reg_write(UC_X86_REG_ESP, sp)
        for reg, value in regs.items():
            emu.reg_write(reg, value)
        self.start(start, until)
        return emu.reg_read(UC_X86_REG_EIP), emu.reg_read(UC_X86_REG_ESP) - sp


def pe_sections(data):
    return [(base.IMAGE_BASE + rva, max(vsize, rsize), bytes(data[raw:raw + min(rsize, vsize or rsize)]))
            for _, rva, vsize, raw, rsize, _ in base.Headers(data).sections(data)]


IDENTITY = [1.0, 0, 0, 0, 0, 1.0, 0, 0, 0, 0, 1.0, 0, 0, 0, 0, 1.0]


def translation(x, y, z):
    return IDENTITY[:12] + [x, y, z, 1.0]


class Game:
    """A made-up match around one sponge: the world (its physics world, the
    hit manager, the tick grid's origin 50, twenty places), a player in place
    3 (kit 0) with an inventory, a damage model of four pools, modifiers, the
    cook and the config resource."""
    PLACE = 3

    def __init__(self, run, options_bytes):
        self.run = r = run
        r.emu.mem_write(CORE, bytes(0x20000))
        self.log = []
        # the config resource ([res]+108h the root), the dictionary item (+22Ah is_stack)
        r.emu.mem_write(CONFIG, loaded(options_bytes, CONFIG))
        self.resource = r.allocate(0x200)
        r.word(self.resource + 0x108, CONFIG)
        r.word(self.resource + 0xD0, 1)
        self.resource_ptr = r.allocate(4)
        r.word(self.resource_ptr, self.resource)
        self.dict_item = r.allocate(0x240)
        r.emu.mem_write(self.dict_item + 0x22A, b"\x01")
        # GetCurrentThreadId (the resources' constructor 0xF7192)
        r.word(0x870118, r.stub(lambda r: 0x77, 0, name="GetCurrentThreadId"))
        # allocation: the cooks' allocator (0xE4F90)
        r.stub(lambda r: r.allocate(r.emu.reg_read(UC_X86_REG_EAX)), 4, at=0xE4F90, name="allocate")
        # physics: shapes and bodies
        self.shapes, self.bodies = [], []
        r.stub(self.make_shape, 0, at=0x7A390, name="make_shape")
        r.stub(self.make_body, 0, at=0x357100, name="make_body")
        r.stub(lambda r: self.log.append(("destroy_shape", r.emu.reg_read(UC_X86_REG_ESI))), 0, at=0x7A1B0)
        r.stub(lambda r: r.arg(0), 0, at=0x42A390, name="most_derived")
        allocator = r.allocate(0x20)
        r.word(allocator, r.vtable({6: (lambda r: self.log.append(("free_body", r.arg(0))), 0x10)}))
        # pthreads3_allocator's free (0xEB5B0), the physics allocator's and the splash's vector's
        r.stub(lambda r: self.log.append(("free_body", r.arg(0))) if r.emu.reg_read(UC_X86_REG_ECX) == allocator
               else None, 0x10, at=0xEB5B0)
        r.word(0x1F1D384, allocator)
        body_slots = {
            1: (lambda r: r.emu.reg_read(UC_X86_REG_ECX) + 0x180, 0),                       # its object
            2: (lambda r: self.log.append(("body_dtor", r.emu.reg_read(UC_X86_REG_ECX))), 4),
            6: (self.body_set_transform, 4), 7: (self.body_get_transform, 4)}
        self.body_vtable = r.vtable(body_slots)
        physics_slots = {
            8: (lambda r: self.log.append(("pw_update", r.arg(0))), 4),
            11: (lambda r: self.log.append(("pw_add", r.arg(0), r.arg(1), r.arg(2))), 0xC),
            14: (lambda r: self.log.append(("pw_remove", r.arg(0), r.arg(1))), 8),
            28: (lambda r: self.log.append(("pw_contact_add", r.arg(0), r.arg(1))), 8),
            29: (lambda r: self.log.append(("pw_contact_remove", r.arg(0), r.arg(1))), 8)}
        self.physics = r.allocate(0x40)
        r.word(self.physics, r.vtable(physics_slots))
        # the Rust patch calls these classes' own functions (one class each: bt_dynamic_rigid_body
        # 0xA1F2F0, bullet_physics_world 0x9E2EBC; engine_026g.tsv): the same answers at their VAs
        for va, (handler, cleanup) in ((0x356F70, body_slots[1]), (0x357060, body_slots[2]), (0x3578B0, body_slots[6]),
                                       (0x357890, body_slots[7]), (0x750F0, physics_slots[8]),
                                       (0x758B0, physics_slots[11]), (0x75A60, physics_slots[14]),
                                       (0x78310, physics_slots[28]), (0x783A0, physics_slots[29])):
            r.stub(handler, cleanup, at=va)
        # bullet_physics_world::ray_test (0x75E20, `ret 20h`): the cloud's ray to the floor; a floor at
        # `floor` under every point above it for the walker collision's filter (24h/2), else no hit
        self.floor, self.rays = None, []
        r.stub(self.ray_test, 0x20, at=0x75E20, name="ray_test")
        r.word(CORE + 0x18FA4, self.physics)
        r.word(CORE + 0x18FBC, 50)
        # the hit manager: its collision world (the splash's queries)
        self.collision = r.allocate(0x40)
        self.targets = []
        r.word(self.collision, r.vtable({19: (self.ray_query, 0x18), 24: (self.sphere_query, 0x14)}))
        self.vector_allocator = r.allocate(0x10)
        r.word(self.vector_allocator, r.vtable({6: (lambda r: None, 0x10)}))
        self.hits = r.allocate(0x100)
        r.word(self.hits + 0x98, self.collision)
        r.word(CORE + 0x18F58, self.hits)
        # places, the player
        self.places = r.allocate(20 * 0x30)
        r.word(CORE + 0x18458, self.places)
        r.word(CORE + 0x1845C, self.places + 20 * 0x30)
        r.word(CORE + 0x18FD8, (1 << 20) - 1)                         # every place in the match
        self.player = self.make_player(self.PLACE)
        # the inventory: slots +10Ch, owner +174h, grenade slot +17Ch, dirty +184h
        self.inventory = r.allocate(0x200)
        r.word(self.player + 0x10C, self.inventory)
        r.word(self.inventory + 0x17C, 0x17)
        self.model = r.allocate(0x400)                 # +389h read by can_start_throw_grenade 0x2E40EC
        # the holder is the player's inventory_holder interface at +108h (base_player's vtable 0xA10B04: slot 2
        # 0x1F1790 the damage model's &[+2E0h], slot 3 0x1F17A0 the player), as every inventory's is
        self.model_ptr = self.player + 0x2E0
        r.word(self.model_ptr, self.model)
        r.word(self.player + 0x108, 0xA10B04)
        r.word(self.inventory + 0x174, self.player + 0x108)
        # the damage model's pools (find_pool 0x2E58B0: +8 the first, +0 next, +80h the name)
        self.pools = {}
        previous = 0
        for name in ("head", "body", "pain", "infection"):
            pool = r.allocate(0x400)
            text = r.allocate(16)
            r.emu.mem_write(text, name.encode() + b"\0")
            r.word(pool + 0x80, text)
            if previous:
                r.word(previous, pool)
            else:
                r.word(self.model + 0x108 + 8, pool)
            previous = pool
            self.pools[name] = pool
        self.scene = self.make_scene()
        self.cook = r.allocate(0x40)
        r.word(self.cook, 0x9FC70C)

    def make_player(self, place):
        r = self.run
        player, profile = r.allocate(0xF500), r.allocate(0x4600)
        r.word(player + 0xD0, 2)  # roster and kit keep the player alive across Use's temporary references
        r.word(player + 0x6B8, profile)
        r.emu.mem_write(player + 0x110 + 4, bytes([place, 0]))       # the game object's id; kit 0 (+115h)
        r.emu.mem_write(player + 0x33C, b"\x01")
        for index in range(0x40):                                        # the modifiers' lists sorted, empty
            r.emu.mem_write(profile + 0xF4 + 0x110 + 0x14 * index + 0x10, b"\x01")
        r.word(self.places + 0x30 * place, player)
        r.emu.mem_write(self.places + 0x30 * place + 0xC, b"\0")
        return player

    def modifier(self, index, value, player=None):
        """The kit's base value S of modifier `index` (no temporaries)."""
        profile = self.run.read((player or self.player) + 0x6B8)
        self.run.float(profile + 0xF4 + 4 * index, value)

    def make_scene(self):
        r = self.run
        scene, world, renderer = r.allocate(0x200), r.allocate(0x6000), r.allocate(0x10)
        r.word(scene + 0x9C, world)
        holder = r.allocate(0x200070)
        r.word(world + 0x5360, holder)
        r.word(holder + 0x200064, renderer)
        self.renderer = renderer
        def shown(r, bit):
            # the render instance's own bit (+10Dh), which the renderer's add and remove set
            instance = r.read(r.emu.reg_read(UC_X86_REG_EAX))
            if instance:
                r.emu.mem_write(instance + 0x10D, bytes([bit]))

        def placed(r, name, bit):
            self.log.append((name, r.emu.reg_read(UC_X86_REG_EAX), r.arg(0), r.arg(1), r.readf(r.arg(2) + 0x30, 3)))
            if bit is not None:
                shown(r, bit)

        def removed(r):
            self.log.append(("remove_model", r.emu.reg_read(UC_X86_REG_EAX), r.arg(0), r.arg(1)))
            shown(r, 0)
        for at, name, bit in ((0x21CD0, "add_model", 1), (0x22280, "update_model", None)):
            r.stub(lambda r, name=name, bit=bit: placed(r, name, bit), 0x10, at=at)
        r.stub(removed, 8, at=0x21F40)
        return scene

    # physics stubs
    def make_shape(self, r):
        dims = r.readf(r.emu.reg_read(UC_X86_REG_ECX), 3)
        shape = r.allocate(0x200)
        self.shapes.append((shape, r.emu.reg_read(UC_X86_REG_EDX), dims, r.readf(r.arg(0), 3), r.arg(1)))
        return shape

    def make_body(self, r):
        body, bullet = r.allocate(0x200), r.allocate(0x200)
        r.word(body, self.body_vtable)
        r.word(body + 0x10, r.arg(1))
        r.word(body + 0x14, bullet)
        r.emu.mem_write(body + 0x100, struct.pack("<16f", *IDENTITY))
        self.bodies.append((body, r.bytes(r.arg(0), 0x50), r.arg(1)))
        return body

    def body_set_transform(self, r):
        body = r.emu.reg_read(UC_X86_REG_ECX)
        r.emu.mem_write(body + 0x100, r.bytes(r.arg(0), 0x40))
        self.log.append(("body_set", body, r.readf(r.arg(0) + 0x30, 3)))

    def body_get_transform(self, r):
        body, out = r.emu.reg_read(UC_X86_REG_ECX), r.arg(0)
        r.emu.mem_write(out, r.bytes(body + 0x100, 0x40))
        return out

    def ray_test(self, r):
        world, result = r.emu.reg_read(UC_X86_REG_ECX), r.arg(0)
        origin, direction = r.readf(r.arg(1), 3), r.readf(r.arg(2), 3)
        length, group, mask = struct.unpack("<f", struct.pack("<I", r.arg(3)))[0], r.arg(4), r.arg(5)
        self.rays.append((world, origin, direction, length, group, mask))
        if (world, direction, group, mask) == (self.physics, [0.0, -1.0, 0.0], 0x24, 2) and self.floor is not None \
                and origin[1] - length <= self.floor <= origin[1]:
            r.floats(result, [origin[0], self.floor, origin[2]])
            r.word(result + 0x1C, self.physics)                       # an object met

    def ray_query(self, r):
        return 0                                                       # nothing between: the result empty

    def sphere_query(self, r):
        # (center, radius, 10h, 40h, &result {begin, end, ..}) cdecl? thiscall, ret 14h; a target with a
        # "pos" is found only when the sphere reaches it
        result = r.arg(4)
        centre = r.readf(r.arg(0), 3)
        radius = struct.unpack("<f", struct.pack("<I", r.arg(1)))[0]
        found = [t for t in self.targets
                 if "pos" not in t or sum((a - b) ** 2 for a, b in zip(centre, t["pos"])) <= (radius + 1e-4) ** 2]
        objects = r.allocate(4 * max(1, len(found)))
        for i, target in enumerate(found):
            r.word(objects + 4 * i, target["object"])
        r.word(result, objects)
        r.word(result + 4, objects + 4 * len(found))
        r.word(result + 8, self.vector_allocator)                     # its allocator frees it (0x3398CA)
        self.log.append(("sphere_query", r.readf(r.arg(0), 3), f32(struct.unpack("<f", struct.pack("<I", r.arg(1)))[0])))


def config_resource(run, at, value):
    """A config resource ([it]+108h the root) for `value` loaded at `at`;
    the pointer to it, as the cooks take it."""
    run.emu.mem_write(at, loaded(bcw.dump(value), at))
    resource, pointer = run.allocate(0x200), run.allocate(4)
    run.word(resource + 0x108, at)
    run.word(resource + 0xD0, 1)
    run.word(pointer, resource)
    return pointer


def child(run, table, *keys):
    """The game's own look-up (0xF6B10), key after key."""
    for key in keys:
        text = run.allocate(len(key) + 1)
        run.emu.mem_write(text, key.encode() + b"\0")
        table, _ = run.call(0xF6B10, regs={UC_X86_REG_EAX: table, UC_X86_REG_EDI: text})
    return table


def splash_of(run, at):
    """The splash parameters at `at` (struct splash)."""
    values = struct.unpack("<I8iI6f", run.bytes(at, 0x40))
    return {"inflictor": values[0], "bodies": list(values[1:9]), "type": values[9], "radius": values[10],
            "min": values[11], "max": values[12], "pierce": values[13], "stamina": values[14],
            "stopping": values[15]}


def check_sensor_lifetime(data, patched, check):
    """A physics object seen by a cloud. Drive the game's holder allocation, overlap
    collection and both destructors, including the last reference in the zone's cook."""
    r = Run(pe_sections(data))
    which = "build" if patched else "original"
    allocations, frees, queued, deleted = [], [], [], []

    def allocate(r):
        size = r.arg(0)
        p = r.allocate(size + 4, 0xCC)
        r.word(p + size, 0x10)  # first word outside the allocation, as at holder+8 in the crash
        allocations.append((p, size))
        return p

    def free(r):
        frees.append((r.emu.reg_read(UC_X86_REG_ECX), r.arg(0), r.read(r.arg(0) + 4)))

    allocator = r.allocate(4)
    r.word(allocator, r.vtable({4: (allocate, 20), 6: (free, 16)}))
    r.stub(lambda r: 0, at=0x420789)  # allocation diagnostics
    r.stub(lambda r: queued.append(r.emu.reg_read(UC_X86_REG_ECX)), at=0xE0210)
    r.stub(lambda r: r.emu.reg_read(UC_X86_REG_ECX), 4, at=0x260860)  # Rattle base
    r.stub(lambda r: None, at=0x22FBB0)  # free a vector's storage
    r.stub(lambda r: None, at=0xF1850)  # unmanaged_resource base
    r.stub(lambda r: deleted.append(r.emu.reg_read(UC_X86_REG_EAX)), at=0x1015E0)
    r.word(0x1F1D9C4, r.allocate(0x40))  # the cook's allocator

    # All five callers of loose_ptr_base, up to each one's store of the owner allocator.
    # The character controller has another vtable before its physics object.
    r.word(0x1F1D384, allocator)
    for start, end, offset in ((0x70E70, 0x70E8D, 4), (0x7B150, 0x7B173, 8), (0x356C20, 0x356C43, 4),
                               (0x357010, 0x357031, 4), (0x3578F0, 0x357913, 4)):
        obj = r.allocate(0x40)
        reached, _ = r.span(start, end, {}, (STOP, obj, 0, 0))
        holder, size = allocations[-1]
        base = obj + offset
        check(f"{which}, constructor {start:#x}: owner and holder point to each other, count one, allocator kept",
              reached == end and r.read(base) == holder and r.read(base + 4) == allocator
              and r.read(holder) == base and r.read(holder + 4) == 1 and r.read(holder + size) == 0x10
              and (size, r.read(holder + 8)) == ((12, allocator) if patched else (8, 0x10)))
        r.call(0x70B70, regs={UC_X86_REG_ESI: base - 4})
        check(f"{which}, constructor {start:#x}: owner alone frees and clears its holder",
              r.read(base) == 0 and frees == [(allocator, holder, 0)])
        frees.clear()

    for order in ("sensor first", "body first", "two sensors", "expiry after body"):
        allocations.clear()
        frees.clear()
        queued.clear()
        deleted.clear()
        body, bullet = r.allocate(0x20), r.allocate(0x100)
        r.word(bullet, r.vtable({1: (lambda r: None, 4)}))
        r.word(0x1F1D384, allocator)
        # bt_dynamic_rigid_body constructs the holder and sets the Bullet object's user pointer.
        made, popped = r.call(0x357010, (body, 0, bullet))
        (holder, size), = allocations
        initial = (made, popped, r.read(body + 4), r.read(holder), r.read(holder + 4))
        r.word(0x1F1D384, 0)  # the final release must use the allocator of this allocation
        ghost, overlaps, objects = r.allocate(0x20), r.allocate(0x120), r.allocate(4)
        r.word(ghost + 0x18, overlaps)
        r.word(overlaps + 0x114, 1)
        r.word(overlaps + 0x11C, objects)
        r.word(objects, bullet)
        zones = []
        for _ in range(2 if order == "two sensors" else 1):
            zone, entries = r.allocate(0x460), r.allocate(4)
            zones.append(zone)
            r.word(zone, 0xA0B87C)
            r.word(zone + 0x108, 0xA0B8A4)
            r.word(zone + 0x110, entries)
            r.word(zone + 0x114, entries)
            r.word(zone + 0x118, entries + 4)
            r.word(zone + 0x124, 1)
            r.call(0x3579F0, (ghost, zone + 0x110))  # collect this ghost's one overlap
        refs = r.read(holder + 4)
        zone = zones[0]
        if order == "sensor first":
            r.call(0x319D30, (zone, 0))  # ordinary cloud expiry
        r.thiscall(0x357060, body, 0)
        last = order != "sensor first"
        check(f"{which}, {order}: the holder starts with one owner and gains a reference per sensor",
              initial == (body, 12, holder, body + 4, 1) and refs == 1 + len(zones)
              and (not last or (r.read(holder), r.read(holder + 4), len(frees)) == (0, len(zones), 0)),
              f"{size} bytes, {refs} references")
        fault = None
        try:
            if order == "expiry after body":
                r.call(0x319D30, (zone, 0))  # release forwards at 0x3094D0
            if patched:
                # The Sponge drops the last resource reference. Its cook runs later.
                item = r.allocate(S_SIZE)
                r.word(item, SYMBOLS["sp_vtable"] + 4)
                if order == "two sensors":
                    for i, z in enumerate(zones):  # two independent Sponge II clouds
                        slot = item + S_GAS + i * GAS_STRIDE
                        r.word(slot, z)
                        r.word(slot + 8, 1)  # Slot::Active
                else:
                    r.word(item + S_ZONE, zone)
                    if r.read(zone + 0x124, 1):
                        r.word(item + S_STATE, SP_CLOUD)
                        r.word(item + STATE_AT, EXPLODED)
                for z in zones:
                    r.word(z + 0xD0, 1)
                r.thiscall(r.read(r.read(item)), item, 0)
                check(f"{order}: Sponge queues each zone once", queued == zones and all(r.read(z + 0xD0) == 0 for z in zones))
            for z in zones:
                r.call(0x256FA0, (z,))  # damage_zone_cook -> damage_zone -> sensor -> loose_ptr
                if z != zones[-1]:
                    check(f"{which}: the second sensor still owns the holder", not frees and r.read(holder + 4) == 1)
        except RuntimeError:
            if patched or not last:
                raise
            fault = tuple(r.emu.reg_read(reg) for reg in (UC_X86_REG_EIP, UC_X86_REG_EAX, UC_X86_REG_ECX))
        if last and not patched:
            ip = 0x3094F2 if order == "expiry after body" else 0x30949F
            check(f"{which}, {order}: last sensor reference faults at {ip:#x} with ECX 0x10",
                  size == 8 and fault == (ip, holder, 0x10) and not frees, str(fault))
        else:
            check(f"{which}, {order}: one free through the allocating instance at count zero, zones deleted",
                  size == (12 if patched else 8) and r.read(holder + size) == 0x10
                  and frees == [(allocator, holder, 0)] and deleted == zones, f"{frees}, {deleted}")


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("original")
    parser.add_argument("--options", help="the pack's gameplay/items/artefacts/artefact_sponge.options")
    parser.add_argument("--pack", default=os.environ.get("SRP_SPONGE_PACK", PACK),
                        help="the content pack's folder (sponge@12: private/content-packs/sponge-12)")
    args = parser.parse_args()
    original = open(args.original, "rb").read()
    code = open(base.default_bin("section"), "rb").read()
    built, _ = base.build(original, "section", code, None, open(base.late_join_bin(), "rb").read())
    options = bcw.dump(sponge_options())
    results = []

    def check(what, ok, detail=""):
        results.append(bool(ok))
        print(f"  {'ok' if ok else 'FAIL'}  {what}" + (f": {detail}" if detail else ""))

    if args.options:
        shipped = bcw.load(args.options)
        mine = sponge_options()
        mine["data"]["passive"] = dict(mine["data"]["passive"], regen_add=f32(1 / 60), timeout_mul=0)
        mine["ui_desc"]["text_descriptions"] = dict(mine["ui_desc"]["text_descriptions"],
                                                    description="st_artefact_sponge_description")
        check("the config written here is the pack's artefact_sponge.options, value for value, but the pack's "
              "passive (regen_add 1/60, timeout_mul 0) and description", shipped == mine)

    check_sensor_lifetime(original, False, check)
    check_sensor_lifetime(built, True, check)
    run = Run(pe_sections(built))
    stock = Run(pe_sections(original))
    game = Game(run, options)
    bone_updates = []                                    # base_player::recompute_damage_collision_bones 0x2DA5B0
    run.stub(lambda r: (bone_updates.append(r.emu.reg_read(UC_X86_REG_ECX)), 1)[1], 4, at=0x2DA5B0)
    stock_game = Game(stock, options)
    r = run

    # 1. The cook: size and construct, type 12 ours, every other type the switch's.
    size, cleanup = r.thiscall(0x25E770, game.cook, game.resource_ptr)
    check("the artefact cook's size for type 12 is the sponge's (8C8h), ret 4", size == S_SIZE and cleanup == 4,
          f"{size:#x}, cleanup {cleanup}")
    effect = r.allocate(4)
    sponge = r.allocate(S_SIZE, 0xAB)
    made, cleanup = r.thiscall(0x25E660, game.cook, sponge, game.resource_ptr, effect, game.scene)
    hit = splash_of(r, sponge + S_SPLASH)
    passive = r.readf(sponge + S_PASSIVE + 0x1C, 6)
    check("construct for type 12: the sponge's vtables, Rattle's object under them (artefact_base, the drawable's "
          "scene), ret 10h",
          made == sponge and cleanup == 0x10 and r.read(sponge) == SYMBOLS["sp_vtable"] + 4
          and r.read(sponge + 0x340) == SYMBOLS["sp_drawable_vtable"] + 4
          and r.read(sponge + S_INFLICTOR) == SYMBOLS["sp_inflictor_vtable"] + 4
          and r.read(sponge + 0x34C) == game.scene and r.read(sponge + STATE_AT) == 0
          and r.read(sponge + 0x27C, 2) == 1 and r.read(sponge + 0x274) == 0 and r.read(sponge + 0x278) == 2000,
          f"{made:#x}, vtable {r.read(sponge):#x}, amount {r.read(sponge + 0x27C, 2)}, spawn {r.read(sponge + 0x278)}")
    check("the config read: duration 15000, throw power 15, passive {0, 1, 0, 1, 1.5, 1}",
          r.read(sponge + S_DURATION) == 15000
          and r.readf(sponge + S_POWER) == 15.0 and passive == [0.0, 1.0, 0.0, 1.0, 1.5, 1.0], str(passive))
    check("the splash's parameters in 0.26g's layout (the grenade set's +278h): radius 10, damage 0.3 (0.69d0's "
          "explosive min and max), pierce 0.1, fire, retail's body list [18] (the hit target face on the Head bone) "
          "then -1, stamina and stopping 0",
          hit["radius"] == 10.0 and hit["min"] == f32(0.3) and hit["max"] == f32(0.3) and hit["pierce"] == f32(0.1)
          and hit["type"] == FIRE and hit["bodies"] == [18] + [-1] * 7
          and hit["stamina"] == 0.0 and hit["stopping"] == 0.0, str(hit))
    check("not armed (m_explode_time_ms -1), the pin in, no body, identity m_transform, its inflictor "
          "{no hit id (FFFFFFFFh, grenade_core's 0x303653), the sponge}, its regeneration node Lifebone's "
          "(0xA1566C|1, 0x312590, the sponge, the passive)",
          explode_of(r, sponge) == NEVER and pin_of(r, sponge) == 0 and r.read(sponge + S_BODY) == 0
          and r.readf(sponge + S_TRANSFORM, 16) == IDENTITY and r.read(sponge + S_INFLICTOR + 4) == NEVER
          and r.read(sponge + S_INFLICTOR + 0xC) == sponge and r.read(sponge + S_NODE) == 0xA1566C | 1
          and r.read(sponge + S_NODE + 8) == 0x312590 and r.read(sponge + S_NODE + 0x10) == sponge
          and r.read(sponge + S_NODE + 0x14) == sponge + S_PASSIVE)
    check("its contacts' callback made (not yet registered): a boost::function of grenade_core's contact kind "
          "(0xA13FAC|1, in place) {sp_contact, 0, the sponge}; no first contact armed",
          struct.unpack("<6I", r.bytes(sponge + S_CONTACT_FN, 0x18)) == (CONTACT_VTABLE | 1, 0, SYMBOLS["sp_contact"],
                                                                         0, sponge, 0)
          and contact_of(r, sponge) == 0 and registered_of(r, sponge) == 0)

    # Type 8 has its own cook. check_rattle_026g exercises that case using Rattle's own config.

    # 1c. The query: model, spawn particle and sound, and the damage zone from data/active/damage_zone.
    asked = []

    def query(r):
        functor = r.arg(0)
        asked.append({"requests": [(r.string(r.read(r.emu.reg_read(UC_X86_REG_EAX) + 8 * i)),
                                    r.read(r.emu.reg_read(UC_X86_REG_EAX) + 8 * i + 4))
                                   for i in range(r.emu.reg_read(UC_X86_REG_ECX))],
                      "functor": r.bytes(functor, 0x18), "allocator": r.arg(1),
                      "creation": [r.read(r.arg(2) + 4 * i) for i in range(r.emu.reg_read(UC_X86_REG_ECX))]
                      if r.arg(2) else [], "parent": r.arg(3), "flag": r.arg(4)})
        if asked[-1]["creation"] and asked[-1]["creation"][-1]:
            asked[-1]["variant"] = r.bytes(asked[-1]["creation"][-1], 0x30)
        return 0
    finished = []
    geometries = []
    for emu in (r, stock):
        emu.stub(query, 0, at=0xE5B60, name="query")
        emu.word(0x1F1D9C4, 0x5A110C)
    r.stub(lambda r: finished.append((r.emu.reg_read(UC_X86_REG_ECX), r.emu.reg_read(UC_X86_REG_EDX),
                                      r.emu.reg_read(UC_X86_REG_ESI), r.emu.reg_read(UC_X86_REG_EDI))), 0, at=0x2EE8D0)
    r.stub(lambda r: geometries.append((r.arg(0), r.arg(1))), 8, at=0x2F8C30)
    parent = r.allocate(0x40)
    _, cleanup = r.thiscall(0x25E800, game.cook, parent, sponge, game.resource_ptr)
    zone_value = child(r, CONFIG, "data", "active", "damage_zone")
    type_id, _ = r.call(0x125790)
    mine = asked[-1] if asked else {}
    functor = struct.unpack("<6I", mine.get("functor", bytes(0x18)))
    variant = struct.unpack("<II24s8xII", mine.get("variant", bytes(0x30)))
    check("a Sponge queries the model, particle, sound and a separate damage_zone for each cloud, "
          "the parent's, flag 1, the cooks' allocator; ret 0Ch",
          cleanup == 0xC and mine.get("requests") == [("item/artefacts/artefact_sponge", 0xF),
                                                      ("fx/artifacts/pre_mochalka1", 0x3D),
                                                      ("artefacts/artefact_appear_default", 257)]
          + [("damage_zone", 0x75)] * (1 + GAS_COUNT)
          and mine.get("parent") == parent and mine.get("flag") == 1 and mine.get("allocator") == 0x5A110C,
          str(mine.get("requests")))
    check("the zone's creation data: a variant<32> (vtable 0x9ED1E4) of data/active/damage_zone's value, itself at "
          "+28h, the binary_config_value type id (0x125790) at +2Ch; none for the other three",
          mine.get("creation", [1])[:3] == [0, 0, 0] and variant[0] == 0x9ED1E4
          and variant[2] == r.bytes(zone_value, 24) and mine["creation"][3:] == [variant[3]] * (1 + GAS_COUNT) and variant[4] == type_id,
          f"type id {type_id:#x}")
    check("the callback: the game's boost::function of a bound member (0xA09374, in place), {sp_loaded, 0, the "
          "sponge}; the cook and the config resource kept in the sponge (+360h, +364h) while it loads, the resource "
          "held",
          functor[0] == BIND_VTABLE | 1 and functor[2:5] == (SYMBOLS["sp_loaded"], 0, sponge)
          and r.read(sponge + S_LOADING) == game.cook and r.read(sponge + S_LOADING + 4) == game.resource
          and r.read(game.resource + 0xD0) == 2, str([hex(v) for v in functor]))
    # the resources come (the resource system copies the function, then calls it)
    def cooked_resources():
        place = r.allocate(REQUESTS * 0x2E0 + 0x200)
        r.word(place + 0x20, r.allocate(0x40))
        resources = []
        for i in range(REQUESTS):
            res = r.allocate(0x480)
            r.word(res + 0xD0, 1)
            r.word(place + 0x2E0 * i + 0x12C, res)
            resources.append(res)
            if i >= 3:
                r.word(res + 0x11C, r.allocate(4))
                r.word(res + 0x120, 1)
                for at in (0x41C, 0x43C):
                    r.word(res + at, r.allocate(0x40))
                    r.word(res + at + 4, 1)
        return place, resources

    results_at, resources = cooked_resources()
    query_done = r.read(results_at + 0x20)
    zone = resources[3]
    copy = r.allocate(0x18)
    r.emu.mem_write(copy, mine["functor"])
    invoker = r.read((functor[0] & ~1) + 4)
    _, invoked_cleanup = r.call(invoker, (copy + 8, results_at))
    shape = r.read(r.read(zone + 0x11C))
    check("driven: sp_loaded(results) through the game's boost invoker 0x202300 (the function's own vtable's): "
          "ecx the sponge, the queries_result its argument, the stack as the invoker left it",
          invoker == 0x202300 and invoked_cleanup == 0 and r.read(sponge + 0x354) == resources[0]
          and r.read(sponge + S_LOADING) == 0 and r.read(sponge + S_LOADING + 4) == 0,
          f"invoker {invoker:#x}, cleanup {invoked_cleanup}")
    check("loaded: Rattle's loader takes the model, particle and sound (+354h..+35Ch), the zone held (+480h), "
          "the cook's finish (cook, &resource, the sponge, the query), the resource let go",
          [r.read(sponge + 0x354 + 4 * i) for i in range(3)] == resources[:3] and r.read(sponge + S_ZONE) == zone
          and r.read(zone + 0xD0) == 2 and finished == [(game.cook, sponge + S_LOADING + 4, sponge, query_done)]
          and r.read(game.resource + 0xD0) == 1, f"finished {finished}")
    check("the zone's collision geometry made from the inline config (as 0x3046F0: 24h bytes, vtables "
          "0xA13428/0xA13454) and loaded (0x2F8C30) from collision_geometries[0]",
          shape and r.read(shape) == 0xA13428 and r.read(shape + 4) == 0xA13454
          and geometries == [(r.read(r.read(z + 0x11C)),
                              r.read(child(r, CONFIG, "data", "active", "damage_zone", "collision_geometries")))
                             for z in resources[3:]], str(geometries))
    check("each Sponge II zone is held independently with its own geometry",
          len({shape for shape, _ in geometries}) == GAS_COUNT + 1 and
          all(r.read(sponge + S_GAS + i * GAS_STRIDE) == z and r.read(z + 0xD0) == 2 and
              r.read(sponge + S_GAS + i * GAS_STRIDE + 4) == r.read(r.read(z + 0x11C))
              for i, z in enumerate(resources[4:])))
    check("one sound zone and one effect zone, their offsets kept (identity: both at the zone's origin)",
          r.read(sponge + S_SOUNDS) == 1 and r.read(sponge + S_EFFECTS) == 1
          and r.readf(sponge + S_SOUND_LOCAL, 16) == IDENTITY and r.readf(sponge + S_EFFECT_LOCAL, 16) == IDENTITY)
    rattle = sponge_options()
    rattle["data"]["type"] = 8
    rattle_queries = []
    for emu in (r, stock):
        before = len(asked)
        pointer = config_resource(emu, CONFIG + 0x8000, rattle)
        emu.thiscall(0x25E800, (game if emu is r else stock_game).cook, emu.allocate(0x40), emu.allocate(0x400), pointer)
        rattle_queries.append(asked[before:][0]["requests"] if len(asked) > before else None)
    check("any other type's query is the original's (Rattle: its three requests)",
          rattle_queries[0] == rattle_queries[1] and rattle_queries[0] is not None and len(rattle_queries[0]) == 3,
          str(rattle_queries[0]))

    # 2. set_world: Rattle's (the world, the drawable linked), the rigid body (0.28's numbers), the zone's drawable.
    vt = lambda obj, slot: r.read(r.read(obj) + 4 * slot)
    _, cleanup = r.thiscall(vt(sponge, 28), sponge, CORE)
    shape, kind, dims, scale, material = game.shapes[-1] if game.shapes else (0, 0, 0, 0, 0)
    body, desc, body_shape = game.bodies[-1] if game.bodies else (0, b"", 0)
    bullet = r.read(body + 0x14) if body else 0
    expected = struct.pack("<4f4fB3x4f6fB3x", 0.3, 0, 0, 0, 0.5, 0, 0.8, 1.0, 0, 0.005, 0.01, 0.01, 0.01,
                           1, 1, 1, 1, 1, 1, 1)
    check("set_world: sphere radius 0.05, default material, resource flag 2, "
          "and a body of 0.28's (and the grenade's) description, damping 0.03 and 0.01; ret 4",
          cleanup == 4 and r.read(sponge + WORLD) == CORE and kind == 3 and dims == [f32(0.05), f32(0.1), f32(0.1)]
          and scale == [1.0, 1.0, 1.0] and material == 0 and r.read(shape + 0xFC) & 2 and desc == expected
          and body_shape == shape and r.read(sponge + S_BODY) == body and r.readf(bullet + 0x104) == f32(0.03)
          and r.readf(bullet + 0x100) == f32(0.01), f"desc {desc.hex()}")
    drawables = []
    at = r.read(game.scene + 0xDC + 4)
    while at and len(drawables) < REQUESTS:
        drawables.append(at)
        at = r.read(at + 8)
    check("the scene's drawables: the sponge's (+340h, by Rattle's 0x25FB30), then all of its zones (+408h)",
          drawables == [sponge + 0x340] + [z + 0x408 for z in resources[3:]]
          and r.read(game.scene + 0xDC + 8) == resources[-1] + 0x408,
          str([hex(d) for d in drawables]))

    # 3. Into the inventory (slot 13) as the game does it: set_inventory, added_to_inventory: the passive on.
    r.word(sponge + 0x25C, game.dict_item)
    r.emu.mem_write(sponge + COUNT, struct.pack("<H", 1))
    r.word(game.inventory + 0x10C + 4 * 13, sponge)
    r.word(sponge + 0xD0, r.read(sponge + 0xD0) + 1)
    r.thiscall(vt(sponge, 10), sponge, game.inventory, 13)
    r.thiscall(vt(sponge, 12), sponge)
    infection = game.pools["infection"]
    check("added_to_inventory: state 3, the node at the end of the infection pool's regeneration list (+2E8h)",
          r.read(sponge + STATE_AT) == 3 and r.read(infection + 0x2EC) == sponge + S_NODE
          and r.read(infection + 0x2F0) == sponge + S_NODE and r.read(sponge + S_LINKED) == infection + 0x2E8)
    info = r.allocate(0x10)
    regen_cases = [(0.0, 8000, 0.5), (0.03, 0, 1.0), (0.1, 2500, 0.0)]
    regen = []
    for speed, timeout, threshold in regen_cases:
        r.emu.mem_write(info, struct.pack("<fIf", speed, timeout, threshold))
        invoker = r.read((r.read(sponge + S_NODE) & ~1) + 4)
        r.call(invoker, (sponge + S_NODE + 8, 0, info))
        regen.append(struct.unpack("<fIf", r.bytes(info, 12)))
    check("the node through the game's invoker (0x312640) and Lifebone's callback: (s+0)x1, (t+0)x1, (th+1.5)x1",
          regen == [(0.0, 8000, 2.0), (f32(0.03), 0, 2.5), (f32(0.1), 2500, 1.5)], str(regen))

    # 4. The press: the grenade slot, the throw state's way in (0x2E4090), the pin, the release.
    _, cleanup = r.thiscall(vt(sponge, 11), sponge, 1, 100000)
    check("a press (not armed) puts it in the grenade slot (inventory +17Ch = its slot 13); ret 8",
          cleanup == 8 and r.read(game.inventory + 0x17C) == 13)

    def weapon_core(emu, player):
        core, mode, holder_if = emu.allocate(0x600), emu.allocate(0x40), emu.allocate(0x10)
        emu.word(core + 0x278, mode)
        emu.word(mode + 0x20, mode)                       # +20h -> +24h: not 4
        emu.word(core + 0x5EC, 6)
        emu.word(core + 8, player)
        # the player's damage model through its holder interface (+108h, slot 2: &[+2E0h]): +389h below 2
        if not emu.read(player + 0x108):
            emu.word(player + 0x108, 0xA10B04)
            emu.word(player + 0x2E0, emu.allocate(0x400))
        return core
    core = weapon_core(r, game.player)
    entered, _ = r.thiscall(0x2E4090, core)
    stock_inventory = stock.allocate(0x200)
    stock_item = stock.allocate(S_SIZE)
    stock.word(stock_item, 0xA06124)                      # an artefact (Rattle's vtable): +64h returns 0
    stock.word(stock_inventory + 0x17C, 13)
    stock.word(stock_inventory + 0x10C + 4 * 13, stock_item)
    stock.word(stock_game.player + 0x10C, stock_inventory)
    stock_core = weapon_core(stock, stock_game.player)
    try:
        stock.thiscall(0x2E4090, stock_core)
        stock_fault = None
    except RuntimeError as error:
        stock_fault = str(error)
    check("the throw state's way in (0x2E4090) takes it: not in the air; the original, with an artefact there, "
          "reads its grenade set through null (0x30A090: [0+25Ch])",
          (entered & 0xFF) == 1 and stock_fault and "eip 0x30a090" in stock_fault, stock_fault)
    throw_state, substate = r.allocate(0x200), r.allocate(0x200)
    r.word(throw_state, 0xA1C1B0)                        # weapon_core_throw_grenade_state's vtable
    weapon = r.allocate(0x700)                           # the player's held weapon_core (+8 the player)
    r.word(weapon, 0xA11094)
    r.word(weapon + 8, game.player)
    r.word(weapon + 0x330, throw_state)                  # its FSM's current state
    idle_state = r.allocate(0x200)
    r.word(idle_state, r.vtable({1: (lambda r: None, 0)}))    # the initial state: its enter
    r.word(weapon + 0x328, idle_state)
    r.word(game.player + 0x128, weapon)
    r.word(throw_state + 0x17C, sponge)
    r.emu.mem_write(throw_state + 0x180, b"\xFF")
    r.word(substate + 0x138, throw_state)
    eip, moved = r.span(0x3103C9, 0x3103E3, {UC_X86_REG_ESI: substate, UC_X86_REG_EAX: 100050, UC_X86_REG_EDI: 0})
    check("pull enters state 7 without a deadline", eip == 0x3103E3 and pin_of(r, sponge) == 1
          and r.read(throw_state + 0x180, 1) == 0 and r.read(sponge + STATE_AT) == ARMED
          and explode_of(r, sponge) == NEVER and contact_of(r, sponge) == CONTACT_ARMED)
    eip, _ = r.span(0x33A66D, 0x33A692, {UC_X86_REG_ESI: throw_state, UC_X86_REG_EAX: 0})
    check("is_ready (0x33A66D): no zone on, not done", eip == 0x33A692, f"eip {eip:#x}")
    _, cleanup = r.thiscall(vt(sponge, 11), sponge, 0, 100060)
    check("release clears the selected slot without starting a timer",
          r.read(game.inventory + 0x17C) == 0x17 and r.read(sponge + STATE_AT) == ARMED
          and explode_of(r, sponge) == NEVER)
    pull_pin(r, sponge, 100100)
    r.thiscall(vt(sponge, 11), sponge, 1, 100100)
    check("a press or a pull while armed changes nothing but the grenade slot (17h)",
          r.read(game.inventory + 0x17C) == 0x17 and explode_of(r, sponge) == NEVER)

    # 5. The throw (0x33A7BB): from the hand's transform, along the aim's z, 15 x the holder's throw modifier (27).
    game.modifier(27, 0.2)
    aim = [1.0, 0, 0, 0, 0, 1.0, 0, 0, 0.6, 0, 0.8, 0, 5.0, 1.6, 7.0, 1.0]
    r.floats(game.player + 0x44C, aim)
    hand = translation(5.2, 1.5, 7.1)
    frame = [0, 0, 0, 0] + [struct.unpack("<I", struct.pack("<f", v))[0] for v in hand]
    game.log.clear()
    eip, moved = r.span(0x33A7BB, 0x33A7D9, {UC_X86_REG_ESI: throw_state, UC_X86_REG_EDI: game.player}, frame)
    linear = r.readf(bullet + 0x140, 3)
    thrown_velocity = r.bytes(bullet + 0x140, 12)       # kept: the later cases unmap this world
    angular = r.readf(bullet + 0x150, 3)
    check("thrown: the body at the hand's transform into the physics world (818h, 8), velocity (0.6, 0, 0.8) x 15 "
          "x 1.2 (0.26g's setter keeps it with z negated), no spin, the slot retains the item until consumed",
          eip == 0x33A7D9 and moved == 0 and ("body_set", body, [f32(5.2), 1.5, f32(7.1)]) in game.log
          and ("pw_add", body, 0x818, 8) in game.log and physics_of(r, sponge) == game.physics
          and [round(v, 4) for v in linear] == [10.8, 0.0, -14.4] and angular == [0.0, 0.0, 0.0]
          and r.read(sponge + COUNT, 2) == 1,
          f"velocity {linear}, log {game.log}")
    check("its contacts' callback registered with the body after it went in (the physics world's vt+70h, as "
          "grenade_core::throw_grenade 0x303C10 does it): once",
          [e for e in game.log if e[0] == "pw_contact_add"] == [("pw_contact_add", body, sponge + S_CONTACT_FN)]
          and game.log.index(("pw_add", body, 0x818, 8)) < game.log.index(("pw_contact_add", body, sponge + S_CONTACT_FN))
          and registered_of(r, sponge) == 1, str(game.log))
    entered, _ = r.thiscall(0x2E4090, core)
    check("in the air it is no longer a way into the throw state (0.28's grenade_set_base[6])", (entered & 0xFF) == 0)

    def contact(obj):
        """a contact of obj's body, as the physics world's step reports it: the registered function through
        the game's invoker (its vtable's +4: (the function's buffer, &contact_point))"""
        fn = obj + S_CONTACT_FN
        invoker = r.read((r.read(fn) & ~1) + 4)
        _, cleanup = r.call(invoker, (fn + 8, r.allocate(0x40)))
        return invoker, cleanup

    # Flight, contact, and the cloud.
    events = []
    zone_vtable = r.vtable({7: (lambda r: events.append(("zone_on_activate", r.emu.reg_read(UC_X86_REG_ECX), r.arg(0))), 4)})
    r.word(zone, zone_vtable)
    r.stub(lambda r: (events.append(("activate", r.arg(0), r.arg(1))), r.emu.mem_write(r.arg(0) + 0x1C, b"\x01"))
           and None, 8, at=0x3080B0)
    g = lambda: zone_hit(r)
    r.stub(lambda r: events.append(("zone_tick", r.emu.reg_read(UC_X86_REG_ECX), r.arg(0), r.arg(1), r.arg(2),
                                    g(), r.readf(ZONE_HIT + 20))),
           0xC, at=0x319A70)
    r.stub(lambda r: (events.append(("zone_off", r.arg(0), r.arg(1))), r.emu.mem_write(r.arg(0) + 0x124, b"\x00"))
           and None, 8, at=0x319D30)
    placed = {}

    def geometry_set(r):
        placed[r.emu.reg_read(UC_X86_REG_ECX)] = r.bytes(r.arg(0), 0x40)
        events.append(("geometry_set", r.emu.reg_read(UC_X86_REG_ECX), r.readf(r.arg(0) + 0x30, 3)))

    def geometry_get(r):
        r.emu.mem_write(r.arg(0), placed.get(r.emu.reg_read(UC_X86_REG_ECX), bytes(0x40)))
        return r.arg(0)
    r.stub(geometry_set, 4, at=0x2F8FE0)
    r.stub(geometry_get, 4, at=0x2F9030)
    splashes, given = [], []
    def note_given(r):
        params = r.emu.reg_read(UC_X86_REG_ESI)
        instigator = r.read(r.read(params) + 8)
        given.append((r.bytes(params, 0x40), r.bytes(instigator + 4, 1)[0] if instigator else None))
    r.stub(lambda r: note_given(r) or splashes.append((splash_of(r, r.emu.reg_read(UC_X86_REG_ESI)), r.arg(0), r.readf(r.arg(1), 3),
                                      r.arg(2), r.read(r.read(r.emu.reg_read(UC_X86_REG_ESI)) + 8))), 0xC, at=0x339630)
    game.modifier(12, 0.5)
    game.modifier(11, 0.1)
    r.word(sponge + 0xD0, 2)                              # the anomaly's reference and the slot's
    time, flight = 100100, []
    impact = 103050
    game.floor = 0.25                                    # the walker collision under the throw
    while time < impact:
        time += 50
        place = translation(5.2 + (time - 100100) / 1000.0, 1.5, 7.1 + (time - 100100) / 500.0)
        # tipped over at the contact (a quarter turn about x), as a thrown body turns with the hand bone
        r.floats(body + 0x100, place if time < impact else [1.0, 0, 0, 0, 0, 0, 1.0, 0, 0, -1.0, 0, 0] + place[12:])
        game.log.clear()
        if time == impact:
            contact(sponge)
        r.thiscall(vt(sponge, 29), sponge, 50, time)
        flight.append((time, r.readf(sponge + S_TRANSFORM + 0x30, 3), ("pw_update", body + 0x180) in game.log,
                       r.read(sponge + STATE_AT)))
    before_last = flight[-2]
    check("every flight tick updates the body until contact", all(f[2] for f in flight) and before_last[3] == ARMED
          and before_last[1] == [f32(5.2 + (impact - 50 - 100100) / 1000.0), 1.5,
                                 f32(7.1 + (impact - 50 - 100100) / 500.0)], str(before_last))
    hit, manager, at, when, instigator = splashes[0] if splashes else ({}, 0, [], 0, 0)
    check("at the contact tick 103050, the splash (0.26g's service 0x339630, as a grenade's): its parameters "
          "with the holder's radius (12: x1.5) and damage (11: x1.1) modifiers, the inflictor the sponge's naming "
          "the thrower's game object, where it is, the time",
          len(splashes) == 1 and hit["inflictor"] == sponge + S_INFLICTOR and hit["radius"] == 15.0
          and hit["min"] == f32(f32(0.3) * f32(1.1)) and hit["max"] == f32(f32(0.3) * f32(1.1))
          and hit["pierce"] == f32(0.1)
          and hit["type"] == FIRE and hit["bodies"] == [18] + [-1] * 7 and manager == game.hits
          and at == [f32(5.2 + (impact - 100100) / 1000.0), 1.5, f32(7.1 + (impact - 100100) / 500.0)]
          and when == impact
          and instigator == game.player + 0x110, str(splashes))
    transform = r.readf(sponge + S_TRANSFORM, 16)
    zone_ticks = [e for e in events if e[0] == "zone_tick"]
    check("the cloud upright on the floor below the burst: one ray down from 0.1 m above the burst, 200 m, "
          "the walker collision's filter (24h/2), and m_transform (the zone hits' position, what a world "
          "keeps) and the inflictor's position its hit, not the tipped burst",
          game.rays == [(game.physics, [at[0], f32(at[1] + f32(0.1)), at[2]], [0.0, -1.0, 0.0], 200.0, 0x24, 2)]
          and transform == translation(at[0], 0.25, at[2])
          and r.readf(sponge + S_INFLICTOR + 0x10, 3) == [at[0], 0.25, at[2]], f"{game.rays} {transform}")
    game.floor = None
    check("the zone on (0.28's 0x51E520 as 0.26g's anomaly does it: +1A8h the physics world, its geometries' "
          "ghosts in (0x3080B0), timers reset; its vt+1Ch activation is damage_zone's 0x75AF0, `ret 4`, not called), "
          "its geometry at the cloud's transform, its sound and "
          "effect zones there, the thrower's place (3) kept for its hits",
          ("activate", zone + 0x108, game.physics) in events and not [e for e in events if e[0] == "zone_on_activate"]
          and r.read(zone + 0x1A8) == game.physics and r.read(zone + 0x1CC) == NEVER
          and r.read(zone + 0x1D1, 1) == 0 and ("geometry_set", r.read(r.read(zone + 0x11C)), transform[12:15]) in events
          and r.readf(r.read(zone + 0x41C), 16) == transform and r.readf(r.read(zone + 0x43C), 16) == transform
          and thrower_place_of(r, sponge) == 3,
          f"{r.read(zone + 0x1A8):#x} {r.read(zone + 0x1CC):#x} {r.read(zone + 0x1D1, 1)} sound "
          f"{r.readf(r.read(zone + 0x41C), 16)} effect {r.readf(r.read(zone + 0x43C), 16)} transform {transform} "
          f"owner {thrower_place_of(r, sponge)}")
    check("its contacts' callback out (vt+74h, as grenade_core's 0x303D50) before the body leaves the physics "
          "world", ("pw_contact_remove", body, sponge + S_CONTACT_FN) in game.log and ("pw_remove", body, 1) in game.log
          and game.log.index(("pw_contact_remove", body, sponge + S_CONTACT_FN)) < game.log.index(("pw_remove", body, 1))
          and registered_of(r, sponge) == 0, str(game.log))
    check("the body out of the physics world, the pin in, the passive out, state 8; still in its slot 13 this "
          "tick (a throw state holding it lets it go at its is_ready)",
          ("pw_remove", body, 1) in game.log and physics_of(r, sponge) == 0 and pin_of(r, sponge) == 0
          and r.read(game.inventory + 0x10C + 4 * 13) == sponge and r.read(sponge + SLOT) == 13
          and r.read(sponge + S_LINKED) == 0 and r.read(infection + 0x2EC) == 0 and r.read(sponge + STATE_AT) == EXPLODED)
    check("the same tick the zone ticks (0x319A70: 50, the time, on the tick grid) naming its thrower, the "
          "inflictor and the sponge for the hit hook; nothing named after",
          zone_ticks and zone_ticks[0][1:5] == (zone, 50, impact, 1)
          and zone_ticks[0][5] == (zone, game.player + 0x110, sponge + S_INFLICTOR, sponge) and g() == (0, 0, 0, 0),
          str(zone_ticks[:1]))
    events.clear()
    time += 50
    r.thiscall(vt(sponge, 29), sponge, 50, time)
    still = r.read(game.inventory + 0x10C + 4 * 13) == sponge and held_of(r, sponge) == 1
    r.word(sponge + 0xD0, r.read(sponge + 0xD0) + 1)     # the throw state's own reference to its grenade
    r.word(throw_state + 0x17C, sponge)
    r.thiscall(0x33A490, throw_state)
    time += 50
    r.thiscall(vt(sponge, 29), sponge, 50, time)
    check("held by the throw state that pulled it (the weapon's current state, its +17Ch the sponge): still in "
          "its slot 13 the tick after; that state's finalize (0x33A490: +17Ch 0) and the sponge's next tick let "
          "it go: out of its slot (0x2FC680: slot 13 "
          "empty, the item's inventory none, slot 17h, the inventory dirty), consumed, the state's +17Ch 0",
          still and r.read(game.inventory + 0x10C + 4 * 13) == 0 and r.read(sponge + INVENTORY) == 0
          and r.read(sponge + SLOT) == 0x17 and r.read(game.inventory + 0x184, 1) == 1 and r.read(sponge + 0xD0) == 1
          and r.read(throw_state + 0x17C) == 0 and held_of(r, sponge) == 0)
    while time < impact + 15000 - 50:
        time += 50
        r.thiscall(vt(sponge, 29), sponge, 50, time)
    ticks = [e for e in events if e[0] == "zone_tick"]
    check("the zone ticks every tick for fifteen seconds (0.69d0's duration), still state 8 at 14.95 s",
          len(ticks) == 299 and all(e[1:4] == (zone, 50, impact + 50 * (i + 1)) for i, e in enumerate(ticks))
          and r.read(sponge + STATE_AT) == EXPLODED and not [e for e in events if e[0] == "zone_off"])
    time += 50
    r.thiscall(vt(sponge, 29), sponge, 50, time)
    check("at m_explode_time_ms + duration (118050): the zone off (0x319D30(zone, 0)), state 0, not armed",
          ("zone_off", zone, 0) in events and r.read(sponge + STATE_AT) == 0 and explode_of(r, sponge) == NEVER)

    # 7. The zone's hit call site (0x319C7C..0x319CAC): stock args, or the sponge's while it ticks its zone.
    def site(emu, zone_at, g_values, charge=1.0, damage=0.75):
        hits = []
        receiver = emu.allocate(0x20)
        emu.word(receiver, emu.vtable({8: (lambda e: hits.append(tuple(e.arg(i) for i in range(8))), 0x20)}))
        frame = [0] * 0x40
        frame[0x24 // 4] = struct.unpack("<I", struct.pack("<f", 0.25))[0]    # the power ([esp+24h])
        frame[0x10 // 4] = struct.unpack("<I", struct.pack("<f", damage))[0]  # the hit ([esp+20h] after 10h bytes)
        frame[0x9C // 4] = 123456                                              # the time ([esp+0B4h] after 18h)
        zone_obj = emu.allocate(0x200)
        emu.word(zone_obj + 0x1BC, 4)
        if emu is not stock:
            set_zone_hit(emu, g_values, charge)
        emu.emu.reg_write(UC_X86_REG_ECX, receiver)
        # to the loop's jnz after the call: the hook at 0x319CAC gives EBX back (0)
        eip, moved = emu.span(0x319C7C, 0x319CB1, {UC_X86_REG_EDI: zone_at or zone_obj, UC_X86_REG_EBX: 0,
                                                   UC_X86_REG_ECX: receiver, UC_X86_REG_ESI: 0, UC_X86_REG_EBP: 0x1C},
                              frame)
        ebx = emu.emu.reg_read(UC_X86_REG_EBX)
        if emu is not stock:
            set_zone_hit(emu, ())
        return eip, moved, hits, zone_obj, ebx
    _, _, stock_hits, _, _ = site(stock, 0, ())
    eip, moved, plain_hits, _, plain_ebx = site(r, 0, (0x77777777, 1, 2, 3))
    mine = r.allocate(0x200)
    r.word(mine + 0x1BC, 4)
    eip2, moved2, sponge_hits, _, sponge_ebx = site(r, mine, (mine, game.player + 0x110, sponge + S_INFLICTOR, sponge))
    part = STACK + 0x8000 + 0x28                           # [esp+3Ch] after 14h bytes: the part's name
    check("the zone's hit (the receiver's vt+20h): the original's (time, 0, &part, type, hit, power, 0, 0) for any "
          "zone; for the zone a sponge ticks the thrower's game object, its inflictor and it in the three 0s; "
          "the loop's EBX 0 again after the call",
          stock_hits == plain_hits and len(stock_hits) == 1 and stock_hits[0][0] == 123456
          and stock_hits[0][1] == 0 and stock_hits[0][2] == part and stock_hits[0][3] == 4
          and stock_hits[0][6:] == (0, 0)
          and struct.unpack("<2f", struct.pack("<2I", *stock_hits[0][4:6])) == (0.75, 0.25)
          and sponge_hits == [(123456, game.player + 0x110, stock_hits[0][2], 4, *stock_hits[0][4:6],
                               sponge + S_INFLICTOR, sponge)] and moved == moved2 and eip == eip2 == 0x319CB1
          and plain_ebx == sponge_ebx == 0,
          f"stock {stock_hits}, sponge {sponge_hits}")

    # 8. The splash (0x339630, the game's own) on made-up players at several distances, against 0.28's damage.
    srun = Run(pe_sections(built))
    sgame = Game(srun, options)
    srun.stub(lambda r: None, 4, at=0x2DA5B0)                     # the player's bones as they are
    recorded = []

    def target(distance, place):
        p = sgame.make_player(place)
        center = (10.0, 0.0, 20.0)
        position = (center[0] + distance, 0.0, center[2])
        obj, owner = srun.allocate(0x40), srun.allocate(0x10)
        matrix = srun.allocate(0x40)
        srun.floats(matrix, translation(*position))
        srun.word(obj, srun.vtable({7: (lambda r, m=matrix: (r.emu.mem_write(r.arg(0), r.bytes(m, 0x40)), r.arg(0))[1],
                                        4)}))
        srun.word(obj + 0xC, owner)
        srun.word(owner, srun.vtable({0: (lambda r, p=p: p + 0x118, 0), 2: (lambda r, p=p: p, 0)}))
        world_matrix = srun.allocate(0x40)
        srun.floats(world_matrix, translation(*position))
        srun.word(p + 0x118, srun.vtable({
            9: (lambda r, place=place: recorded.append((place, tuple(r.arg(i) for i in range(10)))), 0x28),
            10: (lambda r, m=world_matrix: m, 0)}))
        a, b_, c = srun.allocate(0x200), srun.allocate(0x40), srun.allocate(0x40)
        bones = srun.allocate(0x50 * 19)                   # the 19 hit targets' bones
        for i in range(19):
            srun.floats(bones + 0x50 * i, [1.0, 0, 0, 0, 0, 1.0, 0, 0, 0, 0, 1.0, 0, 0, 1.0, 0, 1.0])
        srun.word(p + 0x498, a)
        srun.word(a + 0x12C, b_)
        srun.word(b_ + 0x34, c)
        srun.word(c + 0x18, bones)
        return {"object": obj, "place": place, "distance": distance, "player": p}
    distances = [0.5, 3.0, 7.5, 9.99, 10.5, 14.0]
    sgame.targets = [target(d, 4 + i) for i, d in enumerate(distances)]
    infl = srun.allocate(0x10)
    srun.word(infl + 8, sgame.player + 0x110)
    srun.word(infl + 0xC, 0x1234)

    def splash(pierce, radius=15.0, low=f32(f32(0.05) * f32(1.1)), high=f32(1.5 * f32(1.1)),
               bodies=(6, 0, 1, 7, 11, 12, -1, -1), kind=TOXIC):
        recorded.clear()
        params = srun.allocate(0x40)
        srun.emu.mem_write(params, struct.pack("<I8iI6f", infl, *bodies, kind, radius, low, high, pierce, 0.0, 0.0))
        center = srun.allocate(12)
        srun.floats(center, [10.0, 0.0, 20.0])
        _, cleanup = srun.call(0x339630, (sgame.hits, center, 777), {UC_X86_REG_ESI: params})
        out = {}
        for place, hit in recorded:
            out.setdefault(place, []).append((hit[2], struct.unpack("<f", struct.pack("<I", hit[4]))[0]))
        return cleanup, out, list(recorded)
    cleanup, with_config, _ = splash(0.0)
    check("a splash of pierce 0 (0.28d0's Sponge's own): no hit at all, in 0.26g as in 0.28 (each bone's share is "
          "the pierce left after obstacles over the pierce: 0 here, 0/0 in 0.28, neither above 0); ret 0Ch",
          cleanup == 0xC and with_config == {}, str(with_config))
    retail = f32(f32(0.3) * f32(1.1))
    cleanup, ours_now, raw_now = splash(f32(0.1), low=retail, high=retail, bodies=(18,) + (-1,) * 7, kind=FIRE)
    check("the config's splash (0.69d0's: fire, 0.3 at any distance within the radius (min = max: retail's has no "
          "falloff), pierce 0.1, its body list [18]): every target within the radius 15 hit once, on hit target 18 "
          "(the face: its bone the 19th of the hit targets), fire, 0.33, none outside; ret 0Ch",
          cleanup == 0xC and set(ours_now) == {4 + i for i, d in enumerate(distances) if d <= 15.0}
          and all(v == [(18, v[0][1])] and abs(v[0][1] - retail) <= 1e-6 for v in ours_now.values())
          and all(h[1][3] == FIRE for h in raw_now), str({k: v for k, v in ours_now.items()}))
    cleanup, six_fire, _ = splash(f32(0.1), low=retail, high=retail, kind=FIRE)
    check("the same splash on six bodies: every target within the radius 15 hit with 0.33 fire (the splash itself "
          "works with these numbers)", cleanup == 0xC and set(six_fire) == {4 + i for i, d in enumerate(distances) if d <= 15.0}
          and all(all(abs(x - retail) <= 1e-6 for _, x in v) for v in six_fire.values()),
          str({k: v[0] for k, v in six_fire.items()}))
    cleanup, pierced, raw = splash(1.0)
    lo, hi = f32(f32(0.05) * f32(1.1)), f32(1.5 * f32(1.1))
    expected = {}
    for i, d in enumerate(distances):
        f = f32(f32(15.0 - d) / 15.0)
        if f >= 0:
            expected[4 + i] = f32(f32((hi - lo) * f) + lo)
    got = {place: values for place, values in pierced.items()}
    agree = all(got.get(place) and [b for b, _ in got[place]] == [6, 0, 1, 7, 11, 12]
                and all(abs(v - dmg) <= 1e-6 * max(1.0, dmg) for _, v in got[place]) for place, dmg in expected.items())
    check("with pierce 1 (no obstacle in between): each target within the radius 15 hit on the six bodies with "
          "0.28's damage min + (max - min) x (r - d) / r (0x5412AE..0x5412DC), none outside; the hit names the "
          "thrower (the inflictor's +8), the inflictor and its item (+0Ch), toxic, the time",
          agree and set(got) == set(expected) and all(h[1][0] == 777 and h[1][1] == sgame.player + 0x110
                                                      and h[1][3] == TOXIC and h[1][6] == infl and h[1][9] == 0x1234
                                                      for h in raw),
          str({p: v[0][1] for p, v in got.items()}) + f" expected {expected}")
    splash_inputs = [(d, got[4 + i][0][1] if got.get(4 + i) else None) for i, d in enumerate(distances)]

    def players_take(params, attacker):
        """The game's own splash (0x339630) of the parameters a sponge gave it, its inflictor naming an instigator of
        the place `attacker`, or none, on a player who takes it with the game's own base_player::hit (0x2D9A60). The
        place that each hit reaching base_player::hit_impl (0x2D9B90) names."""
        sgame.targets = [target(3.0, 5)]
        player = sgame.targets[0]["player"]
        srun.word(srun.read(player + 0x118) + 9 * 4, 0x2D9A60)
        bone, records, part = 18, srun.allocate(19 * 0x6C), srun.allocate(0x80)
        srun.word(srun.read(player + 0x498) + 0x120, records)
        srun.word(records + bone * 0x6C + 0x4C, part)
        inflictor, block = srun.allocate(0x10), srun.allocate(0x40)
        if attacker is not None:
            instigator = srun.allocate(0x10)
            srun.emu.mem_write(instigator + 4, bytes([attacker]))
            srun.word(inflictor + 8, instigator)
        srun.emu.mem_write(block, struct.pack("<I", inflictor) + params[4:])
        center = srun.allocate(12)
        srun.floats(center, [10.0, 0.0, 20.0])
        named.clear()
        try:
            srun.call(0x339630, (sgame.hits, center, 777), {UC_X86_REG_ESI: block})
        except UcError as error:
            return f"{error} at {srun.emu.reg_read(UC_X86_REG_EIP):#x}"
        return list(named)
    named = []
    srun.stub(lambda r: named.append(r.bytes(r.arg(1), 0x48)[0x44]), 8, at=0x2D9B90)
    srun.stub(lambda r: None, 8, at=0x12780)                       # the hit bone's name

    # 9. Serialization (0.28's 0x513A70 / 0x513C80) at each stage, through the game's writers; loaded into
    #    a fresh sponge each time, which then writes the same bytes again.
    def resize(r):
        buffer, size = r.emu.reg_read(UC_X86_REG_EAX), r.arg(0)
        if size > r.read(buffer + 8):
            fresh = r.allocate(size + 0x400)
            r.emu.mem_write(fresh, r.bytes(r.read(buffer + 4), r.read(buffer + 0xC)))
            r.word(buffer + 4, fresh)
            r.word(buffer + 8, size + 0x400)
        r.word(buffer + 0xC, size)
    r.stub(resize, 4, at=0x7AB30)
    r.stub(lambda r: r.allocate(0x20), 0, at=0x80450)                # the dump's record
    type_name = r.allocate(8)
    r.stub(lambda r: type_name, 4, at=0x420724)
    zone_io = []

    def zone_serialize(r):
        buffer = r.read(r.arg(0) + 0x14)
        size = r.read(buffer + 0xC)
        if size + 5 > r.read(buffer + 8):
            r.emu.reg_write(UC_X86_REG_EAX, buffer)
        fresh = r.allocate(size + 5)
        r.emu.mem_write(fresh, r.bytes(r.read(buffer + 4), size) + b"ZONE!")
        r.word(buffer + 4, fresh)
        r.word(buffer + 8, size + 5)
        r.word(buffer + 0xC, size + 5)
        zone_io.append(("zone_serialize", r.emu.reg_read(UC_X86_REG_ECX)))

    def zone_deserialize(r):
        reader = r.arg(0)
        zone_io.append(("zone_deserialize", r.emu.reg_read(UC_X86_REG_ECX), r.bytes(r.read(reader + 4), 5)))
        r.word(reader + 4, r.read(reader + 4) + 5)
    serial_slots = {0: (zone_serialize, 8), 1: (zone_deserialize, 0xC),
                    2: (lambda r: zone_io.append(("zone_after", r.emu.reg_read(UC_X86_REG_ECX), r.arg(0))), 4)}
    serial_vtable = r.vtable(serial_slots)
    # the Rust patch calls the serializable's functions (0xA0B900's: 0x3193F0, 0x319470, 0x319E30) directly
    for index, va in enumerate((0x3193F0, 0x319470, 0x319E30)):
        r.stub(*serial_slots[index], at=va)

    def make_sponge(slot):
        memory = r.allocate(S_SIZE, 0xAB)
        r.thiscall(0x25E660, game.cook, memory, game.resource_ptr, r.allocate(4), game.scene)
        r.thiscall(0x25E800, game.cook, r.allocate(0x40), memory, game.resource_ptr)
        functor = asked[-1]["functor"]
        place, results = cooked_resources()
        # the model's render instance (+108h), out of the scene
        r.word(results[0] + 0x108, r.allocate(0x120))
        zone_at = results[3]
        for z in results[3:]:
            r.word(z, zone_vtable)
            r.word(z + 0x130, serial_vtable)
        held = r.allocate(0x18)
        r.emu.mem_write(held, functor)
        r.call(r.read((struct.unpack_from("<I", functor)[0] & ~1) + 4), (held + 8, place))
        r.thiscall(vt(memory, 28), memory, CORE)
        # its anomaly registry id (+27Eh), as an anomaly's artefact has one: patch 78's state-6
        # record (carry.ground_save / ground_load) is read back only for a registered artefact
        r.emu.mem_write(memory + 0x27E, bytes([slot]))
        r.word(memory + 0x25C, game.dict_item)
        r.emu.mem_write(memory + COUNT, struct.pack("<H", 1))
        r.word(memory + 0xD0, 2)
        r.word(game.inventory + 0x10C + 4 * slot, memory)
        r.thiscall(vt(memory, 10), memory, game.inventory, slot)
        r.thiscall(vt(memory, 12), memory)
        return memory, zone_at, r.read(memory + S_BODY)

    def write(obj, dump=False):
        writer, buffer = r.allocate(0x20), r.allocate(0x10)
        r.word(writer + 0x14, buffer)
        r.word(buffer + 4, r.allocate(0x10))
        r.word(buffer + 8, 0x10)
        r.emu.mem_write(0x1F1D32C, b"\x01\x01" if dump else b"\x00\x00")
        r.thiscall(vt(obj, 26), obj, writer, 0)
        r.emu.mem_write(0x1F1D32C, b"\x00\x00")
        names, at = [], r.read(writer + 8)
        while dump and at and len(names) < 64:
            names.append(r.string(r.read(at + 8)))
            at = r.read(at)
        return r.bytes(r.read(buffer + 4), r.read(buffer + 0xC)), names

    def load(obj, blob):
        # a buffer_reader as the game's {begin, cursor, size}: patch 78's state-6 record
        # (carry.ground_load) checks it against them
        reader, source = r.allocate(12), r.allocate(len(blob) + 16)
        r.emu.mem_write(source, blob)
        r.word(reader, source)
        r.word(reader + 4, source)
        r.word(reader + 8, len(blob))
        _, cleanup = r.thiscall(vt(obj, 27), obj, reader, 0, 0)
        return r.read(reader + 4) - source, cleanup

    def round_trip(obj, slot, label):
        blob, names = write(obj, dump=True)
        fresh, fresh_zone, fresh_body = make_sponge(slot)
        zone_io.clear()
        game.log.clear()
        events.clear()
        read, cleanup = load(fresh, blob)
        again, _ = write(fresh)
        return blob, names, fresh, fresh_zone, fresh_body, read == len(blob) and cleanup == 0xC, again == blob

    base_names = ["m_state", "m_time_left_to_cool", "m_last_activation_time_ms"]
    b_sponge, b_zone, b_body = make_sponge(14)
    blob, names, c, c_zone, c_body, read_ok, same = round_trip(b_sponge, 15, "held")
    check("held (state 3): the base's fields, then m_explode_time_ms, m_is_pin_pulled, thrown() (0.28's order and "
          "lines, named in the hash mismatch dump), then ours: the first contact's state, the thrower's place; a "
          "fresh sponge reads them all (ret 0Ch), is held as it was (the passive in), and writes the same bytes",
          read_ok and same and names[-6:] == ["m_explode_time_ms", "m_is_pin_pulled", "thrown()",
                                              "m_contact", "m_zone_owner", "m_throw_state_holds"]
          and blob[-9:] == b"\xff\xff\xff\xff\x00\x00\x00\xff\x00" and r.read(c + STATE_AT) == 3 and r.read(c + S_LINKED),
          f"{names}")
    r.thiscall(vt(b_sponge, 11), b_sponge, 1, 200000)
    pull_pin(r, b_sponge, 200000)
    r.thiscall(vt(b_sponge, 11), b_sponge, 0, 200050)
    blob, names, c, c_zone, c_body, read_ok, same = round_trip(b_sponge, 16, "armed")
    check("armed in the hand (state 7, the pin out, not thrown, the first contact armed): read back the same, "
          "the same bytes again",
          read_ok and same and r.read(c + STATE_AT) == ARMED and explode_of(r, c) == NEVER
          and pin_of(r, c) == 1 and physics_of(r, c) == 0
          and contact_of(r, c) == CONTACT_ARMED and registered_of(r, c) == 0, f"{explode_of(r, c)}")
    r.word(throw_state + 0x17C, b_sponge)
    hand = translation(-3.0, 2.0, 4.0)
    frame = [0, 0, 0, 0] + [struct.unpack("<I", struct.pack("<f", v))[0] for v in hand]
    r.span(0x33A7BB, 0x33A7D9, {UC_X86_REG_ESI: throw_state, UC_X86_REG_EDI: game.player}, frame)
    b_bullet, spin = r.read(b_body + 0x14), r.allocate(12)
    r.floats(spin, [0.5, -1.0, 2.0])
    r.thiscall(0x357750, spin, b_body)                     # some spin, as a bounce would give it
    r.floats(b_body + 0x100, translation(-1.0, 2.5, 7.0))
    r.thiscall(vt(b_sponge, 29), b_sponge, 50, 200100)
    blob, names, c, c_zone, c_body, read_ok, same = round_trip(b_sponge, 17, "thrown")
    c_bullet = r.read(c_body + 0x14)
    check("thrown (state 7 in the air): m_transform, linear_velocity, angular_velocity written; read back the "
          "body goes into the physics world at m_transform with both velocities, the same bytes again",
          read_ok and same and names[-9:] == ["m_explode_time_ms", "m_is_pin_pulled", "thrown()", "m_transform",
                                              "linear_velocity", "angular_velocity", "m_contact", "m_zone_owner",
                                              "m_throw_state_holds"]
          and physics_of(r, c) == game.physics and ("pw_add", c_body, 0x818, 8) in game.log
          and ("pw_contact_add", c_body, c + S_CONTACT_FN) in game.log and registered_of(r, c) == 1
          and contact_of(r, c) == CONTACT_ARMED
          and r.readf(c + S_TRANSFORM, 16) == translation(-1.0, 2.5, 7.0)
          and r.bytes(c_bullet + 0x140, 12) == r.bytes(b_bullet + 0x140, 12)
          and r.bytes(c_bullet + 0x150, 12) == r.bytes(b_bullet + 0x150, 12) and r.readf(c_bullet + 0x150) == 0.5,
          f"{names[-6:]}")
    again_blob = write(b_sponge)[0]
    game.log.clear()
    load(c, again_blob)
    check("loading a thrown state into one already thrown: the body moved there (set transform, the world's "
          "update), not added again, its callback not registered again",
          not [e for e in game.log if e[0] in ("pw_add", "pw_contact_add")]
          and ("pw_update", c_body + 0x180) in game.log and ("body_set", c_body, [-1.0, 2.5, 7.0]) in game.log
          and r.readf(c + S_TRANSFORM, 16) == translation(-1.0, 2.5, 7.0), str(game.log))
    time = 200100
    contact(b_sponge)
    time += 50
    r.thiscall(vt(b_sponge, 29), b_sponge, 50, time)
    r.thiscall(vt(b_sponge, 29), b_sponge, 50, time + 50)
    blob, names, c, c_zone, c_body, read_ok, same = round_trip(b_sponge, 18, "zone")
    check("the zone (state 8): the thrower's place (ours, from the arming), then the zone's serializable (+130h) "
          "and the explosion point (0.28's geometry transform: m_transform, the zone hits' position); read back "
          "the zone is on, read, placed there, m_transform the explosion point, the thrower kept, the same bytes "
          "again",
          read_ok and same and names[-4:] == ["m_contact", "m_zone_owner", "m_throw_state_holds",
                                              "m_damage_zone->get_collision_geometry(0)->transform()"]
          and r.readf(c + S_TRANSFORM + 0x30, 3) == [-1.0, 2.5, 7.0]
          and b"ZONE!" in blob and ("activate", c_zone + 0x108, game.physics) in events
          and ("zone_deserialize", c_zone + 0x130, b"ZONE!") in zone_io and ("zone_after", c_zone + 0x130, CORE) in zone_io
          and thrower_place_of(r, c) == 3 and r.read(c + STATE_AT) == EXPLODED
          and r.readf(r.read(c_zone + 0x43C) + 0x30, 3) == [-1.0, 2.5, 7.0], f"{names[-3:]} {zone_io}")
    r.word(c_zone + 0x124, 1)
    events.clear()
    load(c, round_trip(b_sponge, 13, "x")[0] if False else write(b_sponge)[0])
    r.word(throw_state + 0x17C, 0)                       # its throw state let it go: an artefact after its cloud
    t2 = time + 50
    while t2 < time + 15000:
        t2 += 50
        r.thiscall(vt(b_sponge, 29), b_sponge, 50, t2)
    blob, names, c2, c2_zone, c2_body, read_ok, same = round_trip(b_sponge, 19, "after")
    events.clear()
    load(c, blob)
    check("after (state 0): read back the same, the same bytes again; read into one whose zone is on, the zone "
          "goes off (0x319D30(zone, 1))", read_ok and same and r.read(c2 + STATE_AT) == 0
          and ("zone_off", c_zone, 1) in events and r.read(c + STATE_AT) == 0, str(events))
    # On the ground (patch 78's 6, as a carrier's death leaves any artefact): out of its slot, unarmed.
    g_sponge = make_sponge(20)[0]
    r.call(0x2FC680, regs={UC_X86_REG_EAX: 20, UC_X86_REG_ESI: game.inventory})
    r.word(g_sponge + STATE_AT, 6)
    blob, names, c3, _, _, read_ok, same = round_trip(g_sponge, 21, "ground")
    check("on the ground (state 6, patch 78's, as any artefact): its fields unarmed after the base's and its "
          "ground record; read back the same, held, the same bytes again",
          read_ok and same and r.read(c3 + STATE_AT) == 6 and tag_of(r, c3) == SP_HELD
          and blob[-9:] == b"\xff\xff\xff\xff\x00\x00\x00\xff\x00", f"{blob.hex()}")

    # 10. The draw (the drawable's slot 0): state 7 the model at the hand / the body, else the stock draw's.
    hand_matrix = translation(0.4, 1.7, 0.2)
    r.stub(lambda r: (r.floats(r.arg(0), hand_matrix), r.arg(0))[1], 4, at=0x309F00)
    d_sponge, d_zone, d_body = make_sponge(20)
    drawable = d_sponge + 0x340
    draw = r.read(r.read(drawable))
    model = r.read(drawable + 0x14) + 0x108
    r.word(drawable + 0x10, 3)
    game.log.clear()
    r.thiscall(draw, drawable)
    check("held (state 3): the stock draw (no model calls)", not [e for e in game.log if "model" in e[0]])
    r.thiscall(vt(d_sponge, 11), d_sponge, 1, 300000)
    pull_pin(r, d_sponge, 300000)
    r.thiscall(vt(d_sponge, 11), d_sponge, 0, 300000)
    game.log.clear()
    r.thiscall(draw, drawable)
    r.thiscall(draw, drawable)
    models = [e for e in game.log if "model" in e[0]]
    check("armed in the hand (state 7): the model added at the hand's transform (0x309F00), then updated "
          "(scene_renderer add_model / update_model, the renderer and the scene's +4)",
          [m[0] for m in models] == ["add_model", "update_model"] and all(
              m[1] == model and m[2] == game.renderer and m[3] == game.scene + 4 and m[4] == [f32(0.4), f32(1.7), f32(0.2)]
              for m in models) and r.read(drawable + 0x10) == ARMED, str(models))
    r.word(throw_state + 0x17C, d_sponge)
    r.span(0x33A7BB, 0x33A7D9, {UC_X86_REG_ESI: throw_state, UC_X86_REG_EDI: game.player},
           [0, 0, 0, 0] + [struct.unpack("<I", struct.pack("<f", v))[0] for v in translation(1.0, 1.0, 1.0)])
    r.floats(d_body + 0x100, translation(2.0, 1.0, 3.0))
    r.thiscall(vt(d_sponge, 29), d_sponge, 50, 300050)
    game.log.clear()
    r.thiscall(draw, drawable)
    models = [e for e in game.log if "model" in e[0]]
    check("in the air: the model where the body is", [(m[0], m[4]) for m in models] == [("update_model", [2.0, 1.0, 3.0])],
          str(models))
    contact(d_sponge)
    r.thiscall(vt(d_sponge, 29), d_sponge, 50, 300100)
    game.log.clear()
    r.thiscall(draw, drawable)
    models = [e for e in game.log if "model" in e[0]]
    check("exploded (state 8): the model taken away (remove_model), the stock draw then on (it last drew 8)",
          [m[0] for m in models] == ["remove_model"] and models[0][1:4] == (model, game.renderer, game.scene + 4)
          and r.read(drawable + 0x10) == EXPLODED, str(models))
    # Up in a palm (patch 78's carry presents the same model: the callback's state 5, its model in the
    # scene) when the pull comes with no frame drawn since the carry's end.
    palm = make_sponge(20)[0]
    palm_drawable = palm + 0x340
    r.emu.mem_write(r.read(r.read(palm_drawable + 0x14) + 0x108) + 0x10D, b"\x01")
    r.word(palm_drawable + 0x10, 5)
    r.thiscall(vt(palm, 11), palm, 1, 310000)
    pull_pin(r, palm, 310000)
    r.thiscall(vt(palm, 11), palm, 0, 310000)
    game.log.clear()
    r.thiscall(draw, palm_drawable)
    models = [e for e in game.log if "model" in e[0]]
    check("armed while its model is up in a palm (patch 78's carry): moved to the hand (update_model), "
          "not added a second time", [m[0] for m in models] == ["update_model"]
          and r.read(palm_drawable + 0x10) == ARMED, str(models))

    # 11. Death and back: the base tick (states 0..5) takes the passive off and puts state 5; +38h brings it back.
    alive = make_sponge(21)[0]
    r.emu.mem_write(game.player + 0x33C, b"\x00")
    r.thiscall(vt(alive, 29), alive, 50, 400000)
    dead_ok = r.read(alive + STATE_AT) == 5 and r.read(alive + S_LINKED) == 0
    r.emu.mem_write(game.player + 0x33C, b"\x01")
    r.thiscall(vt(alive, 14), alive)
    check("the holder dead: state 5, the passive out (the base tick 0x313200); back (+38h, 0.28's 0x515190): "
          "state 3, the passive in", dead_ok and r.read(alive + STATE_AT) == 3 and r.read(alive + S_LINKED))
    r.word(alive + STATE_AT, 3)
    r.thiscall(vt(alive, 14), alive)
    check("+38h from any state but 5 changes nothing (0.26g's base would put state 3 from anywhere)",
          r.read(alive + STATE_AT) == 3)

    # 12. Patch 54's one press for every ready artefact of a kind: never a sponge.
    lifebone_like = r.allocate(0x400)
    r.emu.mem_write(lifebone_like, r.bytes(alive, 0x400))
    r.word(lifebone_like, 0xA06124)                       # an artefact of another kind (Rattle's vtable), kind 1
    r.word(lifebone_like + 0x24C, 1)
    r.word(lifebone_like + STATE_AT, 3)
    r.word(lifebone_like + 0x28C, 0)
    r.word(game.inventory + 0x10C + 4 * 16, lifebone_like)
    other = make_sponge(17)[0]
    r.word(game.inventory + 0x10C + 4 * 18, other)
    r.word(game.inventory + 0x17C, 0x17)
    r.stub(lambda r: None, 8, at=0x313350)               # the activation's effect (the artefact, the time)
    r.thiscall(0x313300, lifebone_like, 1, 500000)
    untouched = explode_of(r, other) == NEVER and r.read(other + STATE_AT) == 3 \
        and r.read(game.inventory + 0x17C) == 0x17
    r.thiscall(vt(alive, 11), alive, 1, 500000)
    check("another kind's press (patch 54's fire_kind at 0x313300) fires none of the sponges; a sponge's press "
          "(its own +2Ch) takes that one sponge into the grenade slot, no other",
          untouched and r.read(game.inventory + 0x17C) == r.read(alive + SLOT) and explode_of(r, other) == NEVER
          and r.read(other + STATE_AT) == 3 and r.read(lifebone_like + STATE_AT) == 4)
    r.thiscall(vt(alive, 11), alive, 0, 500050)          # its key let go: the grenade slot 17h again

    # 14. Lifetimes and lockstep (the review of 2026-10-22): each hole of 0.28's closed.
    infection = game.pools["infection"]

    def in_pool(node):
        found, at = 0, r.read(infection + 0x2EC)
        while at and found < 64:
            found += at == node
            at = r.read(at + 0x20)
        return found

    def in_scene(drawable):
        at, seen = r.read(game.scene + 0xDC + 4), []
        while at and len(seen) < 64:
            seen.append(at)
            at = r.read(at + 8)
        return seen.count(drawable)

    def forget_node(node):
        """the node out of the infection pool's list, here (what a destroyed
        world's pool no longer needs)"""
        before, at = 0, r.read(infection + 0x2EC)
        while at and at != node:
            before, at = at, r.read(at + 0x20)
        if not at:
            return
        if before:
            r.word(before + 0x20, r.read(at + 0x20))
        else:
            r.word(infection + 0x2EC, r.read(at + 0x20))
        if not r.read(at + 0x20):
            r.word(infection + 0x2F0, before)

    def remove_from_slot(slot):
        r.call(0x2FC680, regs={UC_X86_REG_EAX: slot, UC_X86_REG_ESI: game.inventory})

    def tap(obj, at):
        """press and release in one tick, the pull after them"""
        r.thiscall(vt(obj, 11), obj, 1, at)
        r.thiscall(vt(obj, 11), obj, 0, at)

    def throw(obj, x, y, z, player=None):
        r.word(throw_state + 0x17C, obj)
        r.span(0x33A7BB, 0x33A7D9, {UC_X86_REG_ESI: throw_state, UC_X86_REG_EDI: player or game.player},
               [0, 0, 0, 0] + [struct.unpack("<I", struct.pack("<f", v))[0] for v in translation(x, y, z)])

    def tick_until(obj, start, state):
        t = start
        contact(obj)
        while r.read(obj + STATE_AT) != state and t < start + 20000:
            t += 50
            r.thiscall(vt(obj, 29), obj, 50, t)
        return t

    # 14a. Out of the inventory while armed in the hand: the passive out of the pool (0.28 left it in);
    #      the sponge falls from the hand, its thrower kept, and explodes where it fell, his.
    a, a_zone, a_body = make_sponge(13)
    r.thiscall(vt(a, 11), a, 1, 600000)
    pull_pin(r, a, 600000)
    r.thiscall(vt(a, 11), a, 0, 600000)
    deadline = explode_of(r, a)
    was_in = in_pool(a + S_NODE)
    game.log.clear()
    remove_from_slot(13)
    a_bullet = r.read(a_body + 0x14)
    check("taken out of its inventory armed in the hand (0x2FC680): the passive out of the holder's pool (0.28's "
          "+30h skipped its armed state and left it there); it falls from the hand (into the physics world there, no "
          "speed), still armed (no timer), the thrower kept",
          was_in == 1 and in_pool(a + S_NODE) == 0 and r.read(a + S_LINKED) == 0 and r.read(a + INVENTORY) == 0
          and r.read(a + STATE_AT) == ARMED and explode_of(r, a) == deadline == NEVER
          and ("body_set", a_body, [f32(0.4), f32(1.7), f32(0.2)]) in game.log and ("pw_add", a_body, 0x818, 8) in game.log
          and physics_of(r, a) == game.physics and r.readf(a_bullet + 0x140, 3) == [0.0, 0.0, 0.0]
          and thrower_place_of(r, a) == 3, f"deadline {deadline} log {game.log}")
    r.floats(a_body + 0x100, translation(0.4, 0.1, 0.2))
    splashes.clear()
    end = tick_until(a, 600000, EXPLODED)
    hit, _, at, when, instigator = splashes[0] if splashes else ({}, 0, [], 0, 0)
    check("it bursts on contact where it fell, the splash the thrower's (his game object, his modifiers: "
          "radius 15)", end == 600050 and len(splashes) == 1 and at == [f32(0.4), f32(0.1), f32(0.2)]
          and instigator == game.player + 0x110 and hit["radius"] == 15.0 and r.read(a + S_INFLICTOR + 8) == 0,
          str(splashes))

    # 14b. Deserialize: the passive follows the state loaded, in and out (0.28 only ever linked it).
    free_one, _, _ = make_sponge(14)
    remove_from_slot(14)
    free_blob = write(free_one)[0]
    held_one, _, _ = make_sponge(15)
    held_blob = write(held_one)[0]
    target_one, _, _ = make_sponge(16)
    linked_first = in_pool(target_one + S_NODE)
    load(target_one, free_blob)
    out_after = (in_pool(target_one + S_NODE), r.read(target_one + S_LINKED), r.read(target_one + STATE_AT))
    load(target_one, held_blob)
    in_after = (in_pool(target_one + S_NODE), r.read(target_one + STATE_AT))
    load(target_one, held_blob)
    check("a rollback's load sets the passive by the state loaded: a held sponge given a state 0 is out of the "
          "pool; given state 3 again it is in once, and once after a second load",
          linked_first == 1 and out_after == (0, 0, 0) and in_after == (1, 3) and in_pool(target_one + S_NODE) == 1,
          f"{linked_first} {out_after} {in_after}")

    # 14c. The zone in a late joiner's world: the explosion point and the thrower from the state, the
    #      instigator found again at each tick from his place, none kept; none for a thrower who left.
    e, e_zone, e_body = make_sponge(17)
    r.thiscall(vt(e, 11), e, 1, 700000)
    pull_pin(r, e, 700000)
    r.thiscall(vt(e, 11), e, 0, 700000)
    throw(e, 1.0, 1.0, 1.0)
    r.floats(e_body + 0x100, translation(6.0, 0.5, -2.0))
    e_end = tick_until(e, 700000, EXPLODED)
    blob, names, j, j_zone, j_body, read_ok, same = round_trip(e, 18, "late")
    events.clear()
    r.thiscall(vt(j, 29), j, 50, e_end + 50)
    position, _ = r.thiscall(r.read(r.read(j + S_INFLICTOR) + 8), j + S_INFLICTOR)
    ticked = [x for x in events if x[0] == "zone_tick"]
    check("a late joiner's sponge from a state-7 world: m_transform the explosion point (6, 0.5, -2), its zone "
          "ticked naming the thrower found from his place, the inflictor naming him for the tick and no one "
          "after, its position the explosion point",
          read_ok and same and r.readf(j + S_TRANSFORM + 0x30, 3) == [6.0, 0.5, -2.0]
          and ticked and ticked[0][5] == (j_zone, game.player + 0x110, j + S_INFLICTOR, j)
          and r.read(j + S_INFLICTOR + 8) == 0 and r.readf(position, 3) == [6.0, 0.5, -2.0], str(ticked))
    r.word(CORE + 0x18FD8, ((1 << 20) - 1) & ~(1 << 3))
    events.clear()
    r.thiscall(vt(j, 29), j, 50, e_end + 100)
    gone = [x for x in events if x[0] == "zone_tick"]
    r.word(CORE + 0x18FD8, (1 << 20) - 1)
    r.word(CORE + 0x1845C, game.places + 3 * 0x30)
    events.clear()
    r.thiscall(vt(j, 29), j, 50, e_end + 150)
    past = [x for x in events if x[0] == "zone_tick"]
    r.word(CORE + 0x1845C, game.places + 20 * 0x30)
    events.clear()
    r.thiscall(vt(j, 29), j, 50, e_end + 200)
    back = [x for x in events if x[0] == "zone_tick"]
    check("the thrower's place out of the match (its bit in world+18FD8h cleared, as 0x2D2040 does at a leave) "
          "or past the places' end: the zone's hits name no one; back in: him again",
          gone and gone[0][5][1] == 0 and past and past[0][5][1] == 0 and back and back[0][5][1] == game.player + 0x110,
          f"{gone} {past} {back}")

    # 14d. The thrower leaves while the sponge is in the air (its bit in world+18FD8h, as at 14c): it bursts, and the
    #      game's own splash and player's hit take what it gives them as a hit by nobody.
    def thrown_and_burst(slot, start, leaves):
        obj, _, body = make_sponge(slot)
        r.thiscall(vt(obj, 11), obj, 1, start)
        pull_pin(r, obj, start)
        r.thiscall(vt(obj, 11), obj, 0, start)
        throw(obj, 1.0, 1.0, 1.0)
        r.floats(body + 0x100, translation(6.0, 0.5, -2.0))
        if leaves:
            r.word(CORE + 0x18FD8, ((1 << 20) - 1) & ~(1 << 3))
        given.clear()
        tick_until(obj, start, EXPLODED)
        r.word(CORE + 0x18FD8, (1 << 20) - 1)
        assert len(given) == 1, given
        return players_take(*given[0])
    stayed, left = thrown_and_burst(10, 750000, False), thrown_and_burst(11, 780000, True)
    check("the burst on a player, through the game's splash and base_player::hit: the thrower's place while the "
          "thrower is in the match, nobody's place (FFh) after the thrower left",
          stayed == [3] and left == [0xFF], f"stayed {stayed}, left {left}")

    # A tap: the release before the pull.
    t, _, t_body = make_sponge(19)
    tap(t, 800000)
    tapped = (explode_of(r, t), contact_of(r, t), r.read(game.inventory + 0x17C))
    tap_blob, _, t2, _, _, read_ok, same = round_trip(t, 20, "tap")
    pull_pin(r, t2, 800050)
    check("a tap (press and release before the pull substate): not armed yet, nothing kept; the pull a tick "
          "later arms it once,  the first contact armed, the thrower its holder",
          tapped == (NEVER, 0, 0x17) and read_ok and same and contact_of(r, t2) == CONTACT_ARMED
          and explode_of(r, t2) == NEVER and r.read(t2 + STATE_AT) == ARMED and thrower_place_of(r, t2) == 3,
          f"{tapped} {explode_of(r, t2)}")
    r.thiscall(vt(t2, 11), t2, 0, 800100)
    again = explode_of(r, t2)
    throw(t2, 2.0, 1.0, 2.0)
    t_end = tick_until(t2, 800050, EXPLODED)
    pull_pin(r, t, 800000)
    check("a quick tap still needs contact, including when pulled the same tick",
          again == NEVER and t_end == 800100 and r.read(t2 + STATE_AT) == EXPLODED and explode_of(r, t) == NEVER)

    # 14e. The destructor (at a match's end, when the world goes in whatever order its parts go) touches
    #      nothing the world owns, as 0.26g's grenade, Spring, Rattle and collision sensor destructors: the
    #      physics world, the holder's pool and the scene's list here are unmapped addresses, so a call into
    #      one or a walk of one faults the case.
    r.stub(lambda r: game.log.append(("rattle_dtor", r.emu.reg_read(UC_X86_REG_ECX), r.arg(0))), 4, at=0x260860)
    r.stub(lambda r: events.append(("destroy_ghost", r.arg(0))), 0, at=0x357BA0)
    r.stub(lambda r: (events.append(("free", r.emu.reg_read(UC_X86_REG_EAX), r.emu.reg_read(UC_X86_REG_ECX))),
                      r.word(r.arg(0), 0)) and None, 0, at=0x1539D0)
    GONE = 0x0BAD0000                                    # nothing is mapped there

    def destroyed_after_its_world(obj):
        """slot 0 with the world's parts gone: (faulted, the log's kinds)"""
        linked = r.read(obj + S_LINKED)
        scene_list = (r.read(game.scene + 0xDC + 4), r.read(game.scene + 0xDC + 8))
        if linked:
            r.word(obj + S_LINKED, GONE)
        if physics_of(r, obj):
            r.word(obj + S_STATE + 0x18, GONE + 0x1000)
        r.word(game.scene + 0xDC + 4, GONE + 0x2000)
        r.word(game.scene + 0xDC + 8, GONE + 0x2000)
        game.log.clear()
        try:
            r.thiscall(vt(obj, 0), obj, 1)
            faulted = None
        except Exception as error:                       # unicorn's UcError: an unmapped read or write
            faulted = str(error)
        r.word(game.scene + 0xDC + 4, scene_list[0])
        r.word(game.scene + 0xDC + 8, scene_list[1])
        return faulted, [x[0] for x in game.log]
    flying, f_zone, f_body = make_sponge(21)
    r.thiscall(vt(flying, 11), flying, 1, 900000)
    pull_pin(r, flying, 900000)
    r.thiscall(vt(flying, 11), flying, 0, 900000)
    throw(flying, 1.0, 2.0, 3.0)
    in_air = physics_of(r, flying) != 0 and r.read(flying + S_LINKED) != 0
    faulted, kinds = destroyed_after_its_world(flying)
    forget_node(flying + S_NODE)
    check("a sponge destroyed in the air with its passive linked, its world gone (its physics world, the "
          "holder's pool and the scene's list unmapped): none of them touched, the body's shape and the body "
          "destroyed (grenade_core's 0x303770 way), then Rattle's destructor; nothing of the world kept",
          in_air and faulted is None and "pw_remove" not in kinds
          and kinds.index("destroy_shape") < kinds.index("free_body") < kinds.index("rattle_dtor")
          and physics_of(r, flying) == 0 and r.read(flying + S_LINKED) == 0 and r.read(flying + S_BODY) == 0
          and r.read(flying + S_ZONE) == 0, faulted or str(kinds))
    spent, s_zone, _ = make_sponge(22)
    made = r.read(r.read(s_zone + 0x11C))
    r.thiscall(vt(spent, 11), spent, 1, 900000)
    pull_pin(r, spent, 900000)
    r.thiscall(vt(spent, 11), spent, 0, 900000)
    throw(spent, 1.0, 2.0, 3.0)
    tick_until(spent, 900000, EXPLODED)
    zone_on_then = r.read(s_zone + 0x124, 1) == 1                     # Z_ACTIVE
    r.word(s_zone + 0xD0, 2)
    set_zone_hit(r, (s_zone, 0, 0, 0))                  # the zone's hit hook's zone: this one
    events.clear()
    extra = [r.read(spent + S_GAS + i * GAS_STRIDE) for i in range(GAS_COUNT)]
    faulted, kinds = destroyed_after_its_world(spent)
    check("every detached zone loses exactly one reference and its owned geometry on teardown",
          all(r.read(z + 0xD0) == 1 and r.read(r.read(z + 0x11C)) == 0 for z in extra))
    order = [x[0] for x in events]
    check("a sponge destroyed with its zone on, its world gone: the zone not switched off (its ghosts were the "
          "physics world's), the geometry it made out of the zone, destroyed (collision_geometry's destructor "
          "0x2F8BE0: its ghost) and freed to the cooks' allocator it came from, its hold on the zone let go, "
          "the zone's hit hook no longer naming it",
          zone_on_then and faulted is None and "zone_off" not in order and order[:2] == ["destroy_ghost", "free"]
          and events[1][1:] == (made, 0x5A110C) and r.read(r.read(s_zone + 0x11C)) == 0
          and r.read(s_zone + 0xD0) == 1 and r.read(ZONE_HIT) == 0, faulted or str(events))

    # 14f. Nothing takes a spent sponge (state 8): a container's can_use (0x31C6B0) wants state 2; the zone
    #      runs on whatever the item's state, and its end touches only a sponge still in state 8.
    container, user, picker_inv = r.allocate(0x80), r.allocate(4), r.allocate(0x200)
    picker = r.allocate(0x200)
    r.word(user, picker)
    r.word(picker + 0x10C, picker_inv)
    r.emu.mem_write(picker_inv + 0x16C, b"\x02")
    z, z_zone, z_body = make_sponge(23)
    r.thiscall(vt(z, 11), z, 1, 1000000)
    pull_pin(r, z, 1000000)
    r.thiscall(vt(z, 11), z, 0, 1000000)
    throw(z, 1.0, 2.0, 3.0)
    z_end = tick_until(z, 1000000, EXPLODED)
    r.word(container + 0x4C, z)
    spent_use, _ = r.thiscall(0x31C6B0, container, user)
    r.word(z + STATE_AT, 2)
    ready_use, _ = r.thiscall(0x31C6B0, container, user)
    r.word(z + STATE_AT, 3)                             # as if something had put it in a hand
    events.clear()
    t_z = z_end
    while t_z < z_end + 15000:
        t_z += 50
        r.thiscall(vt(z, 29), z, 50, t_z)
    z_ticks = [x for x in events if x[0] == "zone_tick"]
    check("a container's can_use: no for the spent sponge (state 8), yes in state 2 (so nothing picks one up "
          "while its zone runs); and were its state changed, the zone still ticks to its end, and the end leaves "
          "that state alone",
          (spent_use & 0xFF) == 0 and (ready_use & 0xFF) == 1 and len(z_ticks) == 300
          and ("zone_off", z_zone, 0) in events and r.read(z + STATE_AT) == 3 and explode_of(r, z) == NEVER,
          f"{spent_use:#x} {ready_use:#x} ticks {len(z_ticks)}")

    # Physics callbacks, player sweep and snapshots between the callback and the tick.
    def thrown_at(slot, pull):
        obj, _, body_at = make_sponge(slot)
        r.thiscall(vt(obj, 11), obj, 1, pull)
        pull_pin(r, obj, pull)
        r.thiscall(vt(obj, 11), obj, 0, pull)
        game.log.clear()
        throw(obj, 1.0, 1.0, 1.0)
        r.floats(body_at + 0x100, translation(4.0, 0.25, -3.0))
        return obj, body_at

    def run_to(obj, start, until, contacts=()):
        """ticks of 50 after start up to until or the explosion; a contact reported before each tick of
        `contacts`; the splashes' times"""
        splashes.clear()
        t = start
        while t < until and r.read(obj + STATE_AT) != EXPLODED:
            t += 50
            if t in contacts:
                contact(obj)
            r.thiscall(vt(obj, 29), obj, 50, t)
        return t, [x[3] for x in splashes]

    def save_load_in_tick(what, obj, slot):
        """A world saved in the explosion's tick and loaded (players tick before the anomaly, so the throw
        state still holds the sponge, +17Ch): its serialize writes the sponge's slot (0x33A51B, the item's
        +254h), its load reads the inventory's slot back (0x33A5AB..0x33A5F7) into the loaded state's +17Ch."""
        eip, _ = r.span(0x33A51B, 0x33A527, {UC_X86_REG_EBX: throw_state})
        written = r.emu.reg_read(UC_X86_REG_EDX) & 0xFF
        player = r.allocate(0x200)
        r.word(player + 0x10C, game.inventory)
        holder_ = r.allocate(0x20)
        r.word(holder_ + 8, player)
        loaded = r.allocate(0x200)
        r.word(loaded + 0x120, holder_)
        reader, source = r.allocate(12), r.allocate(16)
        r.emu.mem_write(source, bytes([written, 0]))
        r.word(reader, source)
        r.word(reader + 4, source)
        r.word(reader + 8, 2)
        refs = r.read(obj + 0xD0)
        try:
            eip2, _ = r.span(0x33A5A2, 0x33A635, {UC_X86_REG_EBX: loaded, UC_X86_REG_EDI: reader})
            fault = None
        except RuntimeError as error:
            eip2, fault = 0, str(error)
        check(f"saved in the tick of {what} and loaded: the throw state's serialize writes slot {slot} (the "
              "sponge's +254h, still in its slot), its load reads the inventory's slot back and holds the same "
              "sponge (+17Ch, one reference more), no fault",
              written == slot and fault is None and eip2 == 0x33A635 and r.read(loaded + 0x17C) == obj
              and r.read(obj + 0xD0) == refs + 1, f"slot {written:#x} {fault} {eip2:#x} {r.read(loaded + 0x17C):#x}")
        r.word(obj + 0xD0, refs)

    early, early_body = thrown_at(9, 2000000)
    contact(early)
    contact(early)
    t, booms = run_to(early, 2000000, 2000050)
    check("even two callbacks on the first flight tick give one immediate burst",
          booms == [2000050] and registered_of(r, early) == 0, str(booms))
    late_obj, late_body = thrown_at(10, 2100000)
    game.log.clear()
    t, booms = run_to(late_obj, 2100000, 2104000, contacts=(2101550,))
    check("a later contact also bursts on the first tick with contact",
          booms == [2101550] and t == 2101550 and r.read(late_obj + STATE_AT) == EXPLODED
          and explode_of(r, late_obj) == 2101550 and r.readf(late_obj + S_TRANSFORM + 0x30, 3) == [4.0, 0.25, -3.0]
          and ("pw_contact_remove", late_body, late_obj + S_CONTACT_FN) in game.log
          and registered_of(r, late_obj) == 0, f"{booms} {t}")
    check("still in its slot 10 at that tick (the throw state holds it until its is_ready)",
          r.read(game.inventory + 0x10C + 4 * 10) == late_obj and r.read(throw_state + 0x17C) == late_obj)
    save_load_in_tick("a contact burst (thrown, the throw state still holding it)", late_obj, 10)
    try:
        eip_l, _ = r.span(0x33A66D, 0x33A696, {UC_X86_REG_ESI: throw_state, UC_X86_REG_EAX: 0})
    except RuntimeError:
        eip_l = 0
    kept = r.read(game.inventory + 0x10C + 4 * 10) == late_obj
    r.word(late_obj + 0xD0, r.read(late_obj + 0xD0) + 1)
    r.thiscall(0x33A490, throw_state)
    t += 50
    r.thiscall(vt(late_obj, 29), late_obj, 50, t)
    check("the throw state's is_ready the tick after: ready (0x33A696), the sponge still in its slot 10; the "
          "state's finalize and the sponge's next tick let it go: out of its slot",
          eip_l == 0x33A696 and kept and r.read(game.inventory + 0x10C + 4 * 10) == 0, f"{eip_l:#x}")
    while t < 2101550 + 15000:
        t += 50
        r.thiscall(vt(late_obj, 29), late_obj, 50, t)
    check("its zone off at 2116550 (the contact's tick + 15 s), state 0",
          r.read(late_obj + STATE_AT) == 0 and explode_of(r, late_obj) == NEVER)
    # the sensor (0.69d0's thrown_with_sensor state, collide_with_player: its tick 0x2003EBF10): a player
    # in its way since the last tick is a contact, under the same rule; the thrower never. The way is
    # swept with the hit manager's collision query (vt+60h, as the splash's); here it finds `game.targets`.
    def person(player):
        obj, owner = r.allocate(0x40), r.allocate(0x10)
        r.word(obj + 0xC, owner)
        r.word(owner, r.vtable({0: (lambda r, p=player: p + 0x118, 0), 2: (lambda r, p=player: p, 0)}))
        return {"object": obj, "place": player, "distance": 0.0}
    enemy, thrower_self = person(game.make_player(8)), person(game.player)
    sensed = []
    for label, targets, pull, slot in (("an enemy after 1.5 s", [enemy], 2500000, 9),
                                       ("an enemy before 1.5 s", [enemy], 2600000, 10),
                                       ("the thrower after 1.5 s", [thrower_self], 2700000, 11)):
        obj, _ = thrown_at(slot, pull)
        early = label.endswith("before 1.5 s")
        game.targets = targets if early else []
        t, booms = run_to(obj, pull, pull + (100 if early else 1550))
        game.targets = targets if not early else []
        t, booms2 = run_to(obj, t, pull + 4000)
        sensed.append((label, booms + booms2, contact_of(r, obj)))
        game.targets = []
    check("a player triggers a burst even on the first flight tick, the thrower does not",
          [b for _, b, _ in sensed] == [[2501600], [2600050], []], str(sensed))

    # the sensor's way starts where the throw put it (m_transform set at the launch, the hand here), the
    # query finds only what its spheres reach, every living player's bones made fresh first, a corpse no
    # contact: armed 1.55 s in the hand, thrown from (1, 1, 1), the body at (4, 0.25, -3) the next tick; a
    # player on the way's first sphere (1/16 of it from the hand)
    on_way = [1.0 + 3.0 / 16, 1.0 - 0.75 / 16, 1.0 - 4.0 / 16]
    corpse_player = game.make_player(9)
    r.emu.mem_write(corpse_player + 0x33C, b"\x00")
    standing = person(game.make_player(10))
    corpse = person(corpse_player)
    way = []
    for label, who, pull, slot in (("a living player", standing, 3600000, 12), ("a corpse", corpse, 3700000, 12)):
        obj, _, body_at = make_sponge(slot)
        r.thiscall(vt(obj, 11), obj, 1, pull)
        pull_pin(r, obj, pull)
        r.thiscall(vt(obj, 11), obj, 0, pull)
        # Keep the item in the throw state during the wind-up. Letting it go cancels the throw.
        r.word(weapon + 0x330, throw_state)
        r.word(throw_state + 0x17C, obj)
        t_w = pull
        while t_w < pull + 1550:
            t_w += 50
            r.thiscall(vt(obj, 29), obj, 50, t_w)
        throw(obj, 1.0, 1.0, 1.0)
        start = r.readf(obj + S_TRANSFORM + 0x30, 3)
        r.floats(body_at + 0x100, translation(4.0, 0.25, -3.0))
        game.targets = [dict(who, pos=on_way)]
        bone_updates.clear()
        t_w, booms = run_to(obj, t_w, pull + 4000)
        game.targets = []
        way.append((label, start, booms, corpse_player in bone_updates, game.player in bone_updates))
    check("the sensor's sweep from where it was thrown (m_transform the hand's at the launch, (1, 1, 1), not a "
          "stale identity or last explosion point), every living player's bones made fresh first (0x2DA5B0, "
          "a corpse's not): a living player on its first sphere bursts it at that tick (3601600); a corpse "
          "there is no contact",
          [(l, st, b, c, g) for l, st, b, c, g in way] ==
          [("a living player", [1.0, 1.0, 1.0], [3601600], False, True),
           ("a corpse", [1.0, 1.0, 1.0], [], False, True)], str(way))

    # Flight without a contact lasts past the old timer.
    plain, _ = thrown_at(11, 2200000)
    t, booms = run_to(plain, 2200000, 2204000)
    check("no timeout after four seconds in flight", not booms and t == 2204000 and
          registered_of(r, plain) and explode_of(r, plain) == NEVER)
    # a contact in the hand (never reported: the body is not in the physics world) and a contact before the pull
    held_obj, _, _ = make_sponge(12)
    contact(held_obj)
    check("a contact of a sponge not armed (held, never pulled) is nothing: the first contact is armed at the pull",
          contact_of(r, held_obj) == 0)
    # the state between the step and the tick: a late joiner's (or a rollback's) game has the contact too
    pend, pend_body = thrown_at(13, 2300000)
    run_to(pend, 2300000, 2301550)
    contact(pend)
    blob, names, j, j_zone, j_body, read_ok, same = round_trip(pend, 14, "contact")
    loaded_contact = (registered_of(r, j), contact_of(r, j), physics_of(r, j) == game.physics)
    splashes.clear()
    r.thiscall(vt(pend, 29), pend, 50, 2301600)
    r.thiscall(vt(j, 29), j, 50, 2301600)
    check("a contact reported but not yet ticked is in the state (m_contact 3): a game that loads it (its body "
          "back in the physics world, its callback registered) explodes at the same tick as the one that wrote it",
          read_ok and same and loaded_contact == (1, CONTACT_ARMED | CONTACT_HIT, True)
          and names[-3:] == ["m_contact", "m_zone_owner", "m_throw_state_holds"]
          and [x[3] for x in splashes] == [2301600, 2301600] and r.read(j + STATE_AT) == EXPLODED == r.read(pend + STATE_AT),
          f"{[x[3] for x in splashes]} {loaded_contact}")

    held, _, _ = make_sponge(20)
    r.word(weapon + 0x330, throw_state)
    r.word(throw_state + 0x17C, held)
    pull_pin(r, held, 3000000)
    contact(held)
    t, booms = run_to(held, 3000000, 3010000)
    check("ten seconds in hand, no burst or timer", not booms and tag_of(r, held) == SP_IN_HAND
          and explode_of(r, held) == NEVER)
    r.word(throw_state + 0x17C, 0)
    r.thiscall(vt(held, 29), held, 50, t + 50)
    check("an interrupted throw restores the passive item", tag_of(r, held) == SP_HELD
          and r.read(held + STATE_AT) == 3)

    # the throw state's own save and load made safe whatever holds what: no grenade held writes slot 17h, and
    # a slot past the slots (17h and up) loads as none (0x33A5BD read inventory+168h there)
    r.word(throw_state + 0x17C, 0)
    eip_s, _ = r.span(0x33A51B, 0x33A527, {UC_X86_REG_EBX: throw_state})
    none_written = r.emu.reg_read(UC_X86_REG_EDX) & 0xFF
    player_ = r.allocate(0x200)
    r.word(player_ + 0x10C, game.inventory)
    holder_ = r.allocate(0x20)
    r.word(holder_ + 8, player_)
    loaded_ = r.allocate(0x200)
    r.word(loaded_ + 0x120, holder_)
    r.word(game.inventory + 0x168, 0x0BAD0000)          # what the original took for an item
    reader_, source_ = r.allocate(12), r.allocate(16)
    r.emu.mem_write(source_, bytes([0x17, 0]))
    r.word(reader_, source_)
    r.word(reader_ + 4, source_)
    r.word(reader_ + 8, 2)
    try:
        eip_l2, _ = r.span(0x33A5A2, 0x33A635, {UC_X86_REG_EBX: loaded_, UC_X86_REG_EDI: reader_})
        fault_l2 = None
    except RuntimeError as error:
        eip_l2, fault_l2 = 0, str(error)
    r.word(game.inventory + 0x168, 0)
    check("the throw state's serialize with no grenade held writes slot 17h (deserialize.grenade_serialize, 0x33A51B), and its load "
          "of slot 17h holds none (sponge_load, 0x33A5AB: not inventory+168h), no fault",
          eip_s == 0x33A527 and none_written == 0x17 and fault_l2 is None and eip_l2 == 0x33A635
          and r.read(loaded_ + 0x17C) == 0, f"{none_written:#x} {fault_l2} {eip_l2:#x}")
    r.word(throw_state + 0x17C, held)

    # a drop while held in the grenade slot (not pulled): the grenade slot given back too
    dropped, _, _ = make_sponge(21)
    r.thiscall(vt(dropped, 11), dropped, 1, 3100000)
    was = r.read(game.inventory + 0x17C)
    remove_from_slot(21)
    check("taken out of its slot while its key holds the grenade slot (a drop, a death): the grenade slot 17h",
          was == 21 and r.read(game.inventory + 0x17C) == 0x17)
    # a stock grenade being cooked (the grenade slot its slot): the Sponge's key changes nothing
    cooking, _, _ = make_sponge(22)
    r.word(game.inventory + 0x17C, 5)
    r.thiscall(vt(cooking, 11), cooking, 1, 3200000)
    after_press = r.read(game.inventory + 0x17C)
    r.thiscall(vt(cooking, 11), cooking, 0, 3200050)
    after_release = r.read(game.inventory + 0x17C)
    r.word(game.inventory + 0x17C, 0x17)
    check("a press and a release of the Sponge's key while a stock grenade is cooked (the grenade slot 5, not "
          "17h): the grenade slot stays 5 (the stock throw state's grenade not released), the Sponge not armed",
          after_press == 5 and after_release == 5 and explode_of(r, cooking) == NEVER,
          f"{after_press} {after_release}")

    # 20. A Sponge's kill in the kill feed: icon 17 (ui_desc/combat_log_icon), the thrower the killer. The
    #     hit as the game makes it: the zone's hit (the receiver's vt+20h, 0x2D9AE0: the hook's instigator,
    #     inflictor and item) and the splash's (vt+24h, base_player::hit 0x2D9A60 and its hit's constructor
    #     0x32B9F0), hit_impl (0x2D9B90) answered with the hit it is given; then hit_impl's kill call as
    #     0x2D9EFC..0x2D9F15 makes it (the time +3Ch, the killer +44h, the bone, the damage source +40h, the
    #     bullet: the inflictor's vtable slot 0, the game's 0x300040) into generate_killed_event 0x2DA170,
    #     whose event node gets the killer (+1) and the weapon icon (+2: the bullet's, else the damage
    #     source's +224h).
    print("  20. a Sponge's kill in the kill feed: icon 17, the thrower credited")
    killer_sponge, _, _ = make_sponge(23)
    pull_pin(r, killer_sponge, 4000000)
    victim = game.make_player(7)
    r.word(victim + 0x120, CORE)
    victim_inventory = r.allocate(0x200)
    r.word(victim + 0x10C, victim_inventory)
    hits_made, on = [], [True]                           # the stubs answer only in this case (False: the game's)
    r.stub(lambda r: (hits_made.append(r.bytes(r.arg(1), 0x48)), None)[1] if on[0] else False, 8, at=0x2D9B90)
    r.stub(lambda r: None if on[0] else False, 8, at=0x12780)   # a part's name (the hit's bone): not read here
    records = r.allocate(0x200)
    record_owner = r.allocate(0x200)
    r.word(victim + 0x118 + 0x380, record_owner)       # base_player::hit is the player's +118h: its +380h
    r.word(record_owner + 0x120, records - 18 * 0x6C)    # hit target 18's record
    r.word(records + 0x4C, r.allocate(0x40))
    thrower_go = game.player + 0x110
    inflictor_at = killer_sponge + S_INFLICTOR
    part = r.allocate(0x80)
    r.word(part + 0x4C, r.allocate(0x40))
    f32w = lambda v: struct.unpack("<I", struct.pack("<f", v))[0]
    # the zone's: (time, instigator, &part, type, hit, power, inflictor, item)
    r.thiscall(0x2D9AE0, victim + 0x118, 4000100, thrower_go, part, FIRE, f32w(0.008), f32w(1.0), inflictor_at,
               killer_sponge)
    # the splash's: (time, instigator, the hit target, type, damage, pierce, inflictor, &a vector, ?, item)
    r.thiscall(0x2D9A60, victim + 0x118, 4000050, thrower_go, 18, FIRE, f32w(0.3), f32w(0.1), inflictor_at,
               r.allocate(16), 0,
               killer_sponge)
    events_made = []
    node = r.allocate(0x40)
    r.stub(lambda r: node if on[0] else False, 0, at=0x2D43B0)
    r.stub(lambda r: (events_made.append(r.bytes(node, 8)), None)[1] if on[0] else False, 0, at=0x2D0A60)
    keep_fa8 = r.read(CORE + 0x18FA8)
    r.word(CORE + 0x18FA8, 0)
    killer_iface = r.read(game.player + 0x118)
    position = r.allocate(0x40)
    r.word(game.player + 0x118, r.vtable({10: (lambda r: position, 0)}))
    bone = r.allocate(8)
    r.emu.mem_write(bone, b"body\0")
    bullet_of = r.read(r.read(inflictor_at))             # the inflictor's slot 0
    kills = []
    for hit in hits_made:
        time_, killer, source = struct.unpack_from("<I", hit, 0x3C)[0], hit[0x44], struct.unpack_from("<I", hit, 0x40)[0]
        bullet, _ = r.call(bullet_of, (), {UC_X86_REG_ECX: struct.unpack_from("<I", hit, 0x20)[0]})
        events_made.clear()
        r.call(0x2DA170, (time_, killer, bone, source, bullet), {UC_X86_REG_ESI: victim})
        kills.append((killer, source == killer_sponge, bullet, events_made[0][1], events_made[0][2]) if events_made
                     else None)
    r.word(game.player + 0x118, killer_iface)
    r.word(CORE + 0x18FA8, keep_fa8)
    on[0] = False
    check("a Sponge's kill, by its cloud (0x2D9AE0) and by its splash (0x2D9A60, 0x32B9F0): the hit names the "
          "sponge its damage source (+40h) and its thrower's place (+44h, 3); the inflictor is not a bullet "
          "(its slot 0 the game's 0x300040: 0); generate_killed_event's event: the killer 3 (the thrower "
          "credited), the weapon icon 17 (the sponge's +224h, its config's ui_desc/combat_log_icon)",
          r.read(killer_sponge + 0x224, 1) == 17 and bullet_of == 0x300040 and len(kills) == 2
          and all(k == (3, True, 0, 3, 17) for k in kills), f"{r.read(killer_sponge + 0x224, 1)} {kills}")

    # 16. Each slot of ours reached through the game's own call site with what the game passes there
    #     (patch_026g.py's INSTALLED_VTABLES name these cases; the self-test fails a slot of ours with none).
    print("  16. through the game's own call sites")
    f32word = lambda v: struct.unpack("<I", struct.pack("<f", v))[0]
    holder = r.allocate(0x200)                           # an anomaly core's +118h: its artefacts at +98h, count +9Ch
    anomaly = holder - 0x118                             # the core: the same list at +1B0h, +1B4h

    def artefacts_of(*objs):
        array = r.allocate(4 * len(objs))
        for i, obj in enumerate(objs):
            r.word(array + 4 * i, obj)
        r.word(holder + 0x98, array)
        r.word(holder + 0x9C, len(objs))
    # slot 11: inventory::action's call (ecx the item; [esp+18h] pressed, [esp+1Ch] the time pushed after it)
    act, _, _ = make_sponge(2)
    r.word(game.inventory + 0x17C, 0x17)
    eip1, moved1 = r.span(0x2FCB20, 0x2FCB33, {UC_X86_REG_ESI: act}, [0] * 6 + [1, 1100000])
    pressed_slot = r.read(game.inventory + 0x17C)
    pull_pin(r, act, 1100010)
    eip2, moved2 = r.span(0x2FCB20, 0x2FCB33, {UC_X86_REG_ESI: act}, [0] * 6 + [0, 1100020])
    check("driven: slot 11, action(pressed, time), through inventory::action 0x2FCB20: the press takes the grenade "
          "slot, release clears it without starting a timer",
          eip1 == eip2 == 0x2FCB33 and moved1 == moved2 == 0 and pressed_slot == 2
          and r.read(game.inventory + 0x17C) == 0x17 and explode_of(r, act) == NEVER
          and r.read(act + STATE_AT) == ARMED, f"deadline {explode_of(r, act)}")
    # slot 29: generic_anomaly_core::tick's loop (edi the core, esi the index; push ebx (time), push ebp (dt))
    throw(act, 1.0, 0.5, 2.0)
    artefacts_of(act)
    splashes.clear()
    late = []
    for when in (1103000, 1103050):
        if when == 1103050:
            contact(act)
        eip, moved = r.span(0x31B690, 0x31B6A2, {UC_X86_REG_EDI: anomaly, UC_X86_REG_ESI: 0,
                                                  UC_X86_REG_EBX: when, UC_X86_REG_EBP: 50})
        late.append((eip, moved, r.read(act + STATE_AT)))
    check("driven: slot 29, tick(dt, time), through generic_anomaly_core::tick's loop 0x31B690: armed until the "
          "contact, the splash and the zone at it (dt and time in their places: swapped, the time would be 50)",
          late == [(0x31B6A2, 0, ARMED), (0x31B6A2, 0, EXPLODED)] and len(splashes) == 1 and splashes[0][3] == 1103050,
          f"{late} {[s[3] for s in splashes]}")
    # slots 26, 27: generic_anomaly_core::serialize's loop (ebx the core's +118h, edi the writer, [ebp+0Ch]
    # the dumper) and deserialize's (edi the same, ebx the reader, [esp+14h] and [esp+18h] its two others)
    ser, _, _ = make_sponge(3)
    direct, _ = write(ser)
    writer, buffer = r.allocate(0x20), r.allocate(0x10)
    r.word(writer + 0x14, buffer)
    r.word(buffer + 4, r.allocate(0x10))
    r.word(buffer + 8, 0x10)
    frame = r.allocate(0x20)
    artefacts_of(ser)
    eip, moved = r.span(0x31B074, 0x31B089, {UC_X86_REG_EBX: holder, UC_X86_REG_ESI: 0, UC_X86_REG_EDI: writer,
                                              UC_X86_REG_EBP: frame})
    through = r.bytes(r.read(buffer + 4), r.read(buffer + 0xC))
    check("driven: slot 26, serialize(writer, dumper), through generic_anomaly_core::serialize's loop 0x31B074: the "
          "same bytes as written directly", eip == 0x31B089 and moved == 0 and through == direct,
          f"{len(through)} / {len(direct)} bytes")
    fresh, _, _ = make_sponge(4)
    reader, source = r.allocate(12), r.allocate(len(direct) + 16)
    r.emu.mem_write(source, direct)
    r.word(reader, source)
    r.word(reader + 4, source)
    r.word(reader + 8, len(direct))
    artefacts_of(fresh)
    eip, moved = r.span(0x31B1A0, 0x31B1BB, {UC_X86_REG_EDI: holder, UC_X86_REG_ESI: 0, UC_X86_REG_EBX: reader},
                        [0] * 8)
    again, _ = write(fresh)
    check("driven: slot 27, deserialize(reader, a, b), through generic_anomaly_core::deserialize's loop 0x31B1A0: "
          "every byte read, the same state written again", eip == 0x31B1BB and moved == 0
          and r.read(reader + 4) - source == len(direct) and again == direct)
    # slot 28: generic_anomaly_core::spawn_artefact's call ([esp+18h] the core, ebp the index x 4, [esp+1Ch] the world)
    spawned, _, _ = make_sponge(5)
    r.word(spawned + WORLD, 0)
    artefacts_of(spawned)
    eip, moved = r.span(0x31B965, 0x31B97E, {UC_X86_REG_EBP: 0}, [0] * 6 + [anomaly, CORE])
    check("driven: slot 28, set_game_world_core(world), through generic_anomaly_core::spawn_artefact 0x31B965: the "
          "world at +248h, its body kept", eip == 0x31B97E and moved == 0 and r.read(spawned + WORLD) == CORE
          and r.read(spawned + S_BODY) != 0)
    # slot 13: inventory::remove_item (eax the slot, esi the inventory) calls the item's +34h
    held, _, _ = make_sponge(6)
    was = in_pool(held + S_NODE)
    remove_from_slot(6)
    check("driven: slot 13, removed_from_inventory, through inventory::remove_item 0x2FC680: a held sponge's "
          "passive out of the pool, state 0", was == 1 and in_pool(held + S_NODE) == 0 and r.read(held + STATE_AT) == 0)
    # slot 31: artefact_base::added_to_inventory (the game's, the sponge's +30h) calls +7Ch
    r.word(game.inventory + 0x10C + 4 * 6, held)
    r.thiscall(vt(held, 10), held, game.inventory, 6)
    r.thiscall(0x313470, held)
    check("driven: slot 31, enable_passive, through artefact_base::added_to_inventory 0x313470: state 3, the node "
          "in the infection pool once", r.read(held + STATE_AT) == 3 and in_pool(held + S_NODE) == 1)
    # slot 33: artefact_base::tick (the game's) with the holder dead calls +84h
    r.emu.mem_write(game.player + 0x33C, b"\x00")
    r.thiscall(0x313200, held, 50, 1200000)
    r.emu.mem_write(game.player + 0x33C, b"\x01")
    check("driven: slot 33, disable_passive, through artefact_base::tick 0x313200 (the holder dead): state 5, the "
          "node out of the pool", r.read(held + STATE_AT) == 5 and in_pool(held + S_NODE) == 0)
    # slot 14: inventory::setup_from_profile's loop (esi the slot's cell) calls each item's +38h
    cell = r.allocate(4)
    r.word(cell, held)
    eip, moved = r.span(0x2FD1A5, 0x2FD1BB, {UC_X86_REG_ESI: cell})
    check("driven: slot 14, revived, through inventory::setup_from_profile's loop 0x2FD1A5: state 3 again, the "
          "passive in", eip == 0x2FD1BB and moved == 0 and r.read(held + STATE_AT) == 3 and in_pool(held + S_NODE) == 1)
    # the drawable: the scene's loop of its drawables (ebx the drawable)
    seen_draw, _, _ = make_sponge(7)
    tap(seen_draw, 1300000)
    pull_pin(r, seen_draw, 1300000)
    game.log.clear()
    r.word(seen_draw + 0x340 + 0x10, 3)
    eip, moved = r.span(0x23DD41, 0x23DD49, {UC_X86_REG_EBX: seen_draw + 0x340})
    check("driven: the drawable's draw, through the scene's loop 0x23DD41: armed in the hand, its model added",
          eip == 0x23DD49 and moved == 0 and [e[0] for e in game.log if "model" in e[0]] == ["add_model"])
    # slot 0: the resource system's delete of a resource whose count fell to 0 (esi the object; `push 0`)
    gone, _, _ = make_sponge(8)
    game.log.clear()
    eip, moved = r.span(0xFBB4E, 0xFBB58, {UC_X86_REG_ESI: gone})
    left = in_pool(gone + S_NODE)
    forget_node(gone + S_NODE)
    check("driven: slot 0, the destructor (flags 0), through the resource system's delete 0xFBB4E: the holder's "
          "pool not walked (the passive's node left as Spring's 0x25EA90 leaves its own), then Rattle's "
          "destructor with the same flags (0: the memory is the resource system's)",
          eip == 0xFBB58 and moved == 0 and left == 1 and r.read(gone + S_LINKED) == 0
          and ("rattle_dtor", gone, 0) in game.log, str([e for e in game.log if e[0] == "rattle_dtor"]))
    # the inflictor's slot 1: base_player::hit_impl's one call of it (ecx the hit's +20h, esi loaded from its
    # +40h, the damage source, after it), made for a source whose slot 25 (+64h) answers, which a Sponge's
    # (0x300040) does not: 0.28's answer, not a grenade
    struck, _, _ = make_sponge(9)
    hit = r.allocate(0x48)
    r.word(hit + 0x20, struck + S_INFLICTOR)
    r.word(hit + 0x40, struck)
    eip, moved = r.span(0x2D9CD5, 0x2D9CE2, {UC_X86_REG_EDI: hit, UC_X86_REG_EAX: 1})
    grenade, source = r.emu.reg_read(UC_X86_REG_EAX), r.emu.reg_read(UC_X86_REG_ESI)
    check("driven: slot 1, the inflictor's is_grenade, through base_player::hit_impl's call 0x2D9CE0: not a "
          "grenade (0)", eip == 0x2D9CE2 and moved == 0 and grenade == 0 and source == struck
          and r.read(r.read(struck) + 4 * 25) == 0x300040, f"{eip:#x} {moved} {grenade} {source:#x}")
    # the inflictor's slot 2: the hit animation selector's hit 0x330890 asks its inflictor argument (esi)
    # where it is, for the hit's direction from its owner
    eip, moved = r.span(0x3308C6, 0x3308CF, {UC_X86_REG_ESI: struck + S_INFLICTOR})
    where = r.emu.reg_read(UC_X86_REG_EAX)
    check("driven: slot 2, the inflictor's position, through the hit animation selector's call 0x3308CD: its "
          "+10h, the position the Sponge keeps there", eip == 0x3308CF and moved == 0
          and where == struck + S_INFLICTOR + 0x10, f"{eip:#x} {moved} {where:#x}")

    # Sponge II: real pull, first contact, inventory release, Use on the other team,
    # rethrow while the first cloud is active, then a throw without the upgrade.
    print("  Sponge II – the same registered item through three throws")
    # The input path asks the diagnostic switches and reads the breadcrumb clock.
    r.word(0x8701B4, r.stub(lambda r: 0, 12, name="GetEnvironmentVariableA"))
    for iat in (0x870158, 0x870150):
        r.word(iat, r.stub(lambda r: (r.word(r.arg(0), 1), r.word(r.arg(0) + 4, 0), 1)[2], 4, name="clock"))
    use = 1 << 21
    packet = r.allocate(8)
    foe, other = game.make_player(12), r.allocate(0x200)
    r.word(r.read(foe + 0x6B8) + 0x45EC, 1)
    r.word(foe + 0x108, 0xA10B04)
    r.word(foe + 0x2E0, game.model)
    r.word(foe + 0x10C, other)
    r.word(other + 0x174, foe + 0x108)
    for player, inv in ((foe, other), (game.player, game.inventory)):
        r.word(player + 0x120, CORE)
        r.word(player + 0x350, CORE)
        r.emu.mem_write(player + 0x33C, bytes([1, 0, 0, 1]))
        r.word(inv + 0x168, inv + 0x10C + 4 * 13)
        r.emu.mem_write(inv + 0x16C, b"\x01")
        r.word(inv + 0x17C, 0x17)
    game.targets.clear()
    game.floor = 0.25
    obj, final_zone, body = make_sponge(13)
    slot = lambda inv: r.read(inv + 0x10C + 4 * 13)
    spent_uses = lambda: r.read(obj + 0x286, 2)
    zone_a, zone_b = (r.read(obj + S_GAS + GAS_STRIDE * i) for i in range(2))
    registry = r.allocate(14 * 4)
    r.word(registry + 13 * 4, obj)
    r.word(CORE + 0x18940, registry)
    r.word(CORE + 0x18944, registry + 14 * 4)

    def launch_at(player, when, x, skilled):
        game.modifier(40, (1 << 18) if skilled else 0, player)
        r.word(player + 0x128, weapon)
        r.word(weapon + 8, player)
        r.word(weapon + 0x330, throw_state)
        r.word(obj + 0xD0, r.read(obj + 0xD0) + 1)  # throw state's reference
        r.word(throw_state + 0x17C, obj)
        r.emu.mem_write(throw_state + 0x180, b"\x00")
        tap(obj, when)
        pull_pin(r, obj, when)
        throw(obj, x, 1., 1., player)
        r.floats(body + 0x100, translation(x, 1., 2.))
        game.modifier(40, 0, player)  # the pin latched the skill
        contact(obj)
        events.clear()
        r.thiscall(vt(obj, 29), obj, 50, when + 50)

    def input_actions(player, now, actions):
        r.word(player + 0x324, now)
        r.word(CORE + 0x18FC0, now)
        r.word(packet + 4, actions)
        r.span(0x2D86E0, 0x2D86E6, {UC_X86_REG_ECX: player}, [STOP, now, packet])
        r.word(player + 0x330, actions)
        r.span(0x2D876F, 0x2D8774, {UC_X86_REG_EDI: player, UC_X86_REG_EAX: player + 0x32C})
        return r.read(player + 0x330)

    def pick(player, inv, now, x):
        r.floats(player + 0x44C, translation(x, 0.35, 1.))
        remaining = input_actions(player, now, use)
        taken = slot(inv) == obj and not remaining & use and r.read(obj + STATE_AT) == 3
        # The input hook remembers a press even when the item was already taken.
        input_actions(player, now + 1, 0)
        return taken

    a, b, last = 4000050, 4001050, 4002050
    launch_at(game.player, a - 50, 4., True)
    eip, _ = r.span(0x33A51B, 0x33A527, {UC_X86_REG_EBX: throw_state})
    check("on the first contact: ground copy on the floor, 70%, throw reference and inventory cleared, "
          "the animation now serializes the empty slot",
          r.read(obj + STATE_AT) == 6 and tag_of(r, obj) == SP_HELD and spent_uses() == 1
          and r.read(obj + 0xD0) == 1 and not slot(game.inventory) and not r.read(obj + S_LINKED)
          and not r.read(throw_state + 0x17C) and r.read(throw_state + 0x180, 1) == 0xFF
          and r.emu.reg_read(UC_X86_REG_EDX) & 0xFF == 0x17 and r.readf(obj + S_TRANSFORM + 0x30, 3) == [4., 0.25, 2.]
          and r.read(zone_a + 0x124, 1) == 1, str((tag_of(r, obj), spent_uses(), r.read(obj + 0xD0))))
    ground, _ = write(obj)
    check("the ground copy and active cloud round-trip together in the impact tick",
          load(obj, ground) == (len(ground), 12) and write(obj)[0] == ground and ground.count(b"ZONE!") == 1)
    check("the enemy takes that same Sponge with Use while gas is live, with one charge spent",
          pick(foe, other, a, 4.) and spent_uses() == 1 and r.read(obj + S_LINKED) and r.read(zone_a + 0x124, 1))
    check("a competing Use cannot take or duplicate the enemy's Sponge",
          not pick(game.player, game.inventory, a, 4.) and not slot(game.inventory) and slot(other) == obj)
    launch_at(foe, b - 50, 8., True)
    ticks = [(e[1], e[5][1]) for e in events if e[0] == "zone_tick"]
    check("the enemy's Sponge II leaves 49%, with both gas zones in their own places and both owners credited",
          not slot(other) and spent_uses() == 2 and r.read(obj + STATE_AT) == 6
          and ticks == [(zone_a, game.player + 0x110), (zone_b, foe + 0x110)]
          and r.readf(r.read(zone_a + 0x41C) + 0x30, 3) == [4., 0.25, 2.]
          and r.readf(r.read(zone_b + 0x41C) + 0x30, 3) == [8., 0.25, 2.], str(ticks))
    pair, _ = write(obj)
    check("rollback removes only the later cloud and replay restores it byte for byte",
          load(obj, ground) == (len(ground), 12) and not r.read(zone_b + 0x124, 1)
          and load(obj, pair) == (len(pair), 12) and write(obj)[0] == pair and pair.count(b"ZONE!") == 2)
    check("original thrower can immediately take the 49% copy back",
          pick(game.player, game.inventory, b, 8.) and spent_uses() == 2)
    launch_at(game.player, last - 50, 12., False)
    r.thiscall(0x33A490, throw_state)
    r.thiscall(vt(obj, 29), obj, 50, last + 50)
    triple, _ = write(obj)
    check("a throw without the skill consumes it and preserves all three cloud records",
          not slot(game.inventory) and r.read(obj + STATE_AT) == EXPLODED and triple.count(b"ZONE!") == 3
          and load(obj, triple) == (len(triple), 12) and write(obj)[0] == triple)
    # Take each restored cloud's live hook arguments through the real damage_zone_core call site.
    events.clear()
    r.thiscall(vt(obj, 29), obj, 50, last + 100)
    amounts = {}
    for tick in (e for e in events if e[0] == "zone_tick"):
        _, _, hits, _, ebx = site(r, tick[1], tick[5], tick[6], 0.008)
        assert len(hits) == 1 and ebx == 0 and hits[0][5] == f32w(0.25)
        assert hits[0][1] == tick[5][1] and hits[0][6:] == tick[5][2:]
        amounts[tick[1]] = round(struct.unpack("<f", struct.pack("<I", hits[0][4]))[0], 7)
    check("overlapping clouds hit at 100%, 70% and 49% after reload, without scaling piercing",
          amounts == {zone_a: 0.008, zone_b: 0.0056, final_zone: 0.00392}, str(amounts))
    for zone_at, end in ((final_zone, last + 7350), (zone_b, b + 10500), (zone_a, a + 15000)):
        r.thiscall(vt(obj, 29), obj, 49, end - 1)
        before_end = r.read(zone_at + 0x124, 1)
        r.thiscall(vt(obj, 29), obj, 1, end)
        check(f"cloud runs until its own deadline {end} ms", before_end and not r.read(zone_at + 0x124, 1))

    # Play the first pickup again, now by an enemy without the skill.
    check("the first impact reloads after all three clouds have ended",
          load(obj, ground) == (len(ground), 12) and spent_uses() == 1 and pick(foe, other, a, 4.))
    launch_at(foe, b - 50, 8., False)
    r.thiscall(0x33A490, throw_state)
    r.thiscall(vt(obj, 29), obj, 50, b + 50)
    strengths = {e[1]: round(e[6], 4) for e in events if e[0] == "zone_tick"}
    check("the unskilled enemy can throw the 70% copy once, with no second drop",
          not slot(other) and r.read(obj + STATE_AT) == EXPLODED and spent_uses() == 1
          and strengths == {zone_a: 1.0, final_zone: 0.7}
          and not pick(game.player, game.inventory, b + 50, 8.) and write(obj)[0].count(b"ZONE!") == 2)
    r.thiscall(vt(obj, 29), obj, 49, b + 10499)
    active = r.read(final_zone + 0x124, 1)
    r.thiscall(vt(obj, 29), obj, 1, b + 10500)
    check("its 10.5 seconds end independently of the first throw's 15 seconds",
          active and not r.read(final_zone + 0x124, 1) and r.read(zone_a + 0x124, 1))
    r.thiscall(vt(obj, 29), obj, 50, a + 15000)

    # 15. The content pack's own config (release/content.tsv sponge@12, SRP_SPONGE_PACK or --pack: its
    #     folder), loaded as the game loads it: the cook reads it, and its passive heals infection 1/60 a second.
    pack_config = os.path.join(args.pack, "files", "gameplay", "items", "artefacts", "artefact_sponge.options")
    if os.path.exists(pack_config):
        prun = Run(pe_sections(built))
        pgame = Game(prun, bcw.dump(bcw.load(pack_config)))
        p = prun
        pvt = lambda obj, slot: p.read(p.read(obj) + 4 * slot)
        psponge = p.allocate(S_SIZE, 0xAB)
        made, _ = p.thiscall(0x25E660, pgame.cook, psponge, pgame.resource_ptr, p.allocate(4), pgame.scene)
        size, _ = p.thiscall(0x25E770, pgame.cook, pgame.resource_ptr)
        phit = splash_of(p, psponge + S_SPLASH)
        data = bcw.load(pack_config)["data"]
        dz = data["active"]["damage_zone"]
        sound = dz["activated_sound"]
        collection = bcw.load(os.path.join(args.pack, "files/sounds/collections", sound + ".sound_collection"))
        check("contact-only pack with a dedicated gas sound and no timer settings",
              not {"ttl_ms", "safe_time", "explode_on_contact", "activation_timeout_s", "mtl_idx"}.intersection(data)
              and dz["activated_sound_resource_id"] == 258 and sound == "artefacts/sponge_burst"
              and collection["collection"]["sound_items"] == [{"filename": sound}]
              and all(os.path.getsize(os.path.join(args.pack, "files/sounds/single", sound + suffix))
                      for suffix in (".high.ogg", ".high.rms", ".raw_options")))
        check("the pack's cloud duration, throw power, passive and splash",
              made == psponge and size == S_SIZE and p.read(psponge + S_DURATION) == 15000
              and p.readf(psponge + S_POWER) == 15.0
              and p.readf(psponge + S_PASSIVE + 0x1C, 6) == [f32(1 / 60), 1.0, 0.0, 0.0, 1.5, 1.0]
              and phit["radius"] == 10.0 and phit["min"] == f32(0.3) and phit["max"] == f32(0.3)
              and phit["pierce"] == f32(0.1) and phit["type"] == FIRE and phit["bodies"] == [18] + [-1] * 7,
              f"{p.readf(psponge + S_PASSIVE + 0x1C, 6)} {phit}")
        # the infection pool as the regeneration tick (0x32A4B0) reads it: Hmax +9Ch, H +A0h, speed +A4h,
        # threshold +A8h, the timeout +ACh, the last hit +B0h, its modifiers +2E8h
        pool = pgame.pools["infection"]
        owner_of = p.allocate(0x400)
        p.word(owner_of + 0x3B0, pgame.player)
        p.word(pool + 0x7C, owner_of)
        p.emu.mem_write(pool + 0x9C, struct.pack("<ffffI", 1.0, 1.0, 0.0, 1.0, 0))
        p.word(pool + 0x30, pool + 0x3C)
        p.word(pool + 0x34, pool + 0x3C)
        p.word(pool + 0xD4, 4)
        p.stub(lambda r: None, 4, at=0x32B920)
        p.stub(lambda r: None, 0, at=0x32A9C0)
        p.word(psponge + 0x25C, pgame.dict_item)
        p.emu.mem_write(psponge + COUNT, struct.pack("<H", 1))
        p.word(pgame.inventory + 0x10C + 4 * 13, psponge)
        p.word(psponge + 0xD0, 2)
        p.thiscall(pvt(psponge, 10), psponge, pgame.inventory, 13)
        p.thiscall(pvt(psponge, 12), psponge)

        def toxic(h, timeout, dt):
            p.float(pool + 0xA0, h)
            p.word(pool + 0xAC, timeout)
            p.word(pool + 0xB0, 20000)                        # the hit, just now
            p.call(0x32A4B0, (dt, 20000), {UC_X86_REG_EDI: pool})
            return round(p.readf(pool + 0xA0), 5)
        speeds = []
        for uses in (1, 2, 3, 0):
            p.emu.mem_write(psponge + 0x286, struct.pack("<H", uses))
            speeds.append(toxic(0.75, 8000, 1000))
        check("the pack's regeneration slows at 70%, 49% and 34.3% without losing its ceiling or gaining a delay",
              speeds == [0.76167, 0.75817, 0.75572, 0.76667], str(speeds))
        healed = [toxic(0.25, 0, 50), toxic(0.0001, 8000, 1), toxic(0.99, 0, 1000)]
        p.thiscall(pvt(psponge, 33), psponge)
        without = toxic(0.25, 0, 50)
        p.thiscall(pvt(psponge, 31), psponge)
        p.float(pool + 0xA8, 0.0)
        threshold0 = toxic(0.25, 0, 50)
        p.float(pool + 0xA8, 1.0)
        check("owned (picked up: its node on infection, 0x313470), the pool heals 1/60 a second from a toxic hit on "
              "(the regeneration tick 0x32A4B0: a 50 ms tick 0.25 -> 0.25083; a 1 ms tick with a regeneration "
              "timeout of 8 s too: timeout_mul 0), up to full (a 1 s tick from 0.99); not owned, the pool does not "
              "regenerate (speed 0); with a threshold of 0 the same",
              healed == [0.25083, 0.00012, 1.0] and without == 0.25 and threshold0 == 0.25083,
              f"{healed} {without} {threshold0}")
        # the passive's links (14a, 14b) with the pack's numbers: a load of a held state, a death, a removal
        p.emu.mem_write(pgame.player + 0x33C, b"\x00")
        p.thiscall(pvt(psponge, 29), psponge, 50, 30000)
        dead = (p.read(psponge + STATE_AT), toxic(0.25, 0, 50))
        p.emu.mem_write(pgame.player + 0x33C, b"\x01")
        p.thiscall(pvt(psponge, 14), psponge)
        back = toxic(0.25, 0, 50)
        p.call(0x2FC680, regs={UC_X86_REG_EAX: 13, UC_X86_REG_ESI: pgame.inventory})
        removed = toxic(0.25, 0, 50)
        check("with its links: the holder dead (state 5, out) the pool stays hit; back (state 3) it heals again; "
              "taken out of the inventory, it stays hit", dead == (5, 0.25) and back == 0.25083 and removed == 0.25
              and p.read(pool + 0x2EC) == 0, f"{dead} {back} {removed}")
    else:
        print(f"  --  the content pack's config not checked (no {pack_config}: SRP_SPONGE_PACK or --pack)")

    failed = results.count(False)
    if failed:
        sys.exit(f"{failed} case(s) failed")
    print("all cases passed")


if __name__ == "__main__":
    main()
