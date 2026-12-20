#!/usr/bin/env python3
"""Patch 180's Dense Smoke (402) and Toxic Smoke (441) in Unicorn on the built exe
(docs/notes/technical-skills.md, "Dense Smoke and Toxic Smoke").

Each hook runs at its site of the patched exe over a constructed grenade, stack, thrower and
victim (made-up memory, the game's own code around the sites):

- the grenade's tail: the cook asks 270h bytes (0x1F6642); the ctor's last store (0x2483BE) clears
  the tail; the cook's query (0x25E154) of a smoke grenade asks four requests, the fourth
  fx/explosions/smoke_grenade_toxic of class 3Dh, and goes past the native call; another
  grenade's is the native three; the callback (0x25E308) keeps the fourth result with a reference;
  the destructor (0x2483F0) releases it (0x0E0210 at the last reference);
- the blast (0x248720) saves the smoke's kind, explode time and centre. A damaging blast clears it.
- the saved state: grenade_core::serialize (0x303DA0) writes bit 3 or 4 and the cloud's 16 bytes.
  deserialize (0x303F80) reads them back. A rollback to a world without it clears either kind.
- the hits (battery.carrier_tick, 0x2DAAD3): a player whose eyes are in the cloud gets
  base_player::hit (stubbed) with the face, kind 4, the tick's dose, the thrower's place and no source
  item for either team. Outside, dead or before the cloud is full, there is no hit.
- the presentation: the play (0x248908) gives the green instance in EAX for Toxic Smoke and the
  stock one otherwise; the particle tick (0x35DAF5) pauses a Dense Smoke thrower's instance from 2 s
  after the play for rank x 2.9 s, then resumes it.

A constructed match, not a played one. Usage:
    python check_technical_smoke_026g.py ORIGINAL_EXE
"""
import struct
import sys

from unicorn import UC_HOOK_CODE
from unicorn.x86_const import (UC_X86_REG_EAX, UC_X86_REG_EBP, UC_X86_REG_EBX, UC_X86_REG_ECX, UC_X86_REG_EDI,
                               UC_X86_REG_EIP, UC_X86_REG_ESI, UC_X86_REG_ESP, UC_X86_REG_XMM0,
                               UC_X86_REG_EFLAGS)

import patch_026g as base
import check_hide_ui_026g as hide

DATA = 0x30000000
STACK = hide.STACK + 0x8000
GRENADE_VTABLE, GRENADE_SET_VTABLE = 0xA046A0, 0xA0B56C
QUERY, RELEASE, HIT, W_U8, W_U32 = 0xE5B60, 0xE0210, 0x2D9AE0, 0x1F3DE0, 0x1F48A0
TOXIC, DENSE = 995328, 4  # a rank of Toxic Smoke (441), of Dense Smoke (402) in modifier 47


def f32(value):
    return struct.unpack('<I', struct.pack('<f', value))[0]


class Smoke(hide.Run):
    def __init__(self, data):
        super().__init__(data)
        self.emu.mem_map(DATA, 0x100000)
        self.next = DATA
        self.queries, self.released, self.hits, self.written = [], [], [], bytearray()
        for at in (QUERY, RELEASE, HIT, W_U8, W_U32):
            self.emu.hook_add(UC_HOOK_CODE, self.stubbed, begin=at, end=at)

    def block(self, size):
        at = self.next
        self.next += (size + 0xFF) & ~0xFF
        self.emu.mem_write(at, bytes(size))
        return at

    def stubbed(self, emu, address, *_):
        sp = emu.reg_read(UC_X86_REG_ESP)
        ret, pops = self.read(sp), 0
        if address == QUERY:      # EAX the requests, ECX the count; cdecl, the caller cleans
            requests, count = emu.reg_read(UC_X86_REG_EAX), emu.reg_read(UC_X86_REG_ECX)
            self.queries.append([(self.text(self.read(requests + 8 * i)).decode(), self.read(requests + 8 * i + 4))
                                 for i in range(count)])
        elif address == RELEASE:  # ECX the object, EAX its count
            self.released.append(emu.reg_read(UC_X86_REG_ECX))
        elif address == HIT:      # thiscall, eight stack words, ret 20h
            args = [self.read(sp + 4 + 4 * i) for i in range(8)]
            # The descriptor lives in the hook's stack frame. Copy its name
            # while the callback owns the borrow, before the next hook runs.
            args[2] = self.text(self.read(args[2] + 0x4C))
            self.hits.append((emu.reg_read(UC_X86_REG_ECX), args))
            pops = 0x20
        else:                     # w<u8> / w<u32>: EAX the value; writer + 4 names, cdecl? ret 14h
            self.written += bytes(emu.mem_read(emu.reg_read(UC_X86_REG_EAX), 1 if address == W_U8 else 4))
            pops = 0x14
        emu.reg_write(UC_X86_REG_ESP, sp + 4 + pops)
        emu.reg_write(UC_X86_REG_EIP, ret)

    def at(self, start, stop, regs=None, stack=(), xmm=None):
        sp = STACK - 0x400
        for i, value in enumerate(stack):
            self.word(sp + 4 * i, value)
        if xmm is not None:
            self.emu.reg_write(UC_X86_REG_XMM0, f32(xmm))
        for reg, value in (regs or {}).items():
            self.emu.reg_write(reg, value)
        self.emu.reg_write(UC_X86_REG_ESP, sp)
        self.emu.emu_start(start, stop, count=2_000_000)
        eip = self.emu.reg_read(UC_X86_REG_EIP)
        assert eip == stop, (hex(start), hex(eip))
        return sp

    def call(self, start, args, regs=None):
        sp = STACK - 0x400
        self.word(sp, hide.SENTINEL)
        for i, value in enumerate(args):
            self.word(sp + 4 + 4 * i, value)
        for reg, value in (regs or {}).items():
            self.emu.reg_write(reg, value)
        self.emu.reg_write(UC_X86_REG_ESP, sp)
        self.emu.emu_start(start, hide.SENTINEL, count=2_000_000)
        assert self.emu.reg_read(UC_X86_REG_EIP) == hide.SENTINEL, hex(self.emu.reg_read(UC_X86_REG_EIP))

    # -- the fixture -------------------------------------------------------------------------------

    def player(self, place, team, ranks=0, feet=(0.0, 0.0, 0.0), alive=1):
        """A kit-0 player at `place` of `team`, `ranks` in its kit's modifier 47, an empty inventory."""
        player, profile, inventory = self.block(0x800), self.block(0x4800), self.block(0x200)
        self.word(player + 0x6B8, profile)
        self.emu.mem_write(player + 0x114, bytes([place, 0]))
        self.emu.mem_write(player + 0x33C, bytes([alive]))
        self.word(profile + 0x45EC, team)
        self.word(profile + 0xF4 + 0xBC, f32(float(ranks)))
        self.word(player + 0x10C, inventory)
        self.word(inventory + 0x174, player + 0x108)
        self.emu.mem_write(player + 0x43C, struct.pack('<3f', *feet))
        return player

    def stack_of(self, player, damage=0.0, slot=3):
        """A grenade stack in `player`'s slot with one grenade object of the game's class."""
        inventory = self.read(player + 0x10C)
        item, objects, grenade = self.block(0x300), self.block(0x10), self.block(0x270)
        self.word(item, GRENADE_SET_VTABLE)
        self.word(item + 0x250, inventory)
        self.word(item + 0x268, objects)
        self.word(item + 0x26C, objects + 4)
        self.word(item + 0x2A8, f32(damage))
        self.word(objects, grenade)
        self.word(inventory + 0x10C + 4 * slot, item)
        self.word(grenade, GRENADE_VTABLE)
        self.word(grenade + 0xC, item)
        return item, grenade

    def cloud(self, grenade):
        word, blast = self.read(grenade + 0x258), self.read(grenade + 0x25C)
        centre = struct.unpack('<3f', self.emu.mem_read(grenade + 0x260, 12))
        return (word, blast, centre) if word else None


def check_tail(data):
    s = Smoke(data)
    s.at(0x1F6642, 0x1F6647)
    assert s.emu.reg_read(UC_X86_REG_EAX) == 0x270
    grenade = s.block(0x270)
    s.emu.mem_write(grenade + 0x258, b'\xAB' * 0x18)
    s.at(0x2483BE, 0x2483C5, {UC_X86_REG_EDI: grenade, UC_X86_REG_EAX: 0xFFFF})
    assert bytes(s.emu.mem_read(grenade + 0x258, 0x18)) == bytes(0x18)
    print('the grenade\'s tail: 270h bytes asked, the ctor clears it: PASS')

    # the cook's query: a smoke's four requests, another grenade's three (the native call)
    for path, extended in ((b'fx/explosions/smoke_grenade', True), (b'fx/explosions/rgd_5', False)):
        s.queries = []
        names = s.block(0x100)
        s.emu.mem_write(names, b'item/rdg\0'.ljust(0x40, b'\0') + path + b'\0')
        stack = [0x11, 0x22, 0, 0x44, 1] + [0] * 12 + [names, 0xF, names + 0x40, 0x3D, names, 0x100]
        stop = 0x25E162 if extended else 0x25E15D
        s.at(0x25E154, stop, stack=stack)
        if extended:
            assert s.queries == [[('item/rdg', 0xF), (path.decode(), 0x3D), ('item/rdg', 0x100),
                                  ('fx/explosions/smoke_grenade_toxic', 0x3D)]], s.queries
        else:
            assert s.queries == [] and s.emu.reg_read(UC_X86_REG_ECX) == 3
    print('the cook\'s query: a smoke grenade asks its green copy fourth, another grenade its own three: PASS')

    # the callback keeps the fourth with a reference; the dtor releases it
    results, green = s.block(0xA00), s.block(0x400)
    s.word(results + 0x38, 4)
    s.word(results + 0x9CC, green)
    s.word(green + 0xD0, 1)
    s.word(grenade, GRENADE_VTABLE)
    s.at(0x25E308, 0x25E30E, {UC_X86_REG_EDI: grenade, UC_X86_REG_EBX: results})
    assert s.read(grenade + 0x26C) == green and s.read(green + 0xD0) == 2
    s.word(green + 0xD0, 1)        # the result's own reference let go
    s.at(0x2483F0, 0x2483F9, {UC_X86_REG_ECX: grenade})
    assert s.read(grenade + 0x26C) == 0 and s.released == [green], s.released
    print('the cook\'s callback keeps the green instance (a reference), the destructor releases it: PASS')


def check_blast_and_save(data):
    for ranks, damage, tag in ((2 * TOXIC, 0.0, 1), (0, 0.0, 2), (3 * TOXIC, 80.0, 0), (3 * DENSE, 0.0, 2)):
        s = Smoke(data)
        thrower = s.player(1, 0, ranks)
        _, grenade = s.stack_of(thrower, damage)
        s.word(grenade + 0x258, 1)
        s.word(grenade + 0x14C, 12_050)
        s.emu.mem_write(grenade + 0x1C0, struct.pack('<3f', 4.0, 1.25, -9.5))
        s.at(0x248720, 0x248726, {UC_X86_REG_ECX: grenade})
        want = (tag, 12_050, (4.0, 1.25, -9.5)) if tag else None
        assert s.cloud(grenade) == want, (ranks, damage, s.cloud(grenade))
        for thrown in (False, True):
            s.word(grenade + 0x14C, 20_000 if thrown else 0xFFFFFFFF)
            s.emu.mem_write(grenade + 0x154, bytes([int(not thrown)]))
            s.word(grenade + 4, 77)
            writer = s.block(0x40)

            def save(g):
                s.written.clear()
                s.call(0x303DA0, [writer, 0], {UC_X86_REG_ECX: g + 0x10})
                return bytes(s.written)

            cloud = struct.pack('<I3f', 12_050, 4.0, 1.25, -9.5) if tag else b''
            head = bytes([2]) + struct.pack('<II', 20_000, 77) if thrown else bytes([4])
            expected = bytes([head[0] | tag << 3]) + head[1:] + cloud
            assert save(grenade) == expected, bytes(s.written).hex()

            # Drive the actual current_state read and the two native paths, including
            # m_id and explode time on a grenade that is in flight again.
            loaded = s.player(1, 0)
            _, other = s.stack_of(loaded)
            owner = s.block(0x40)
            s.word(loaded + 0x108, owner)
            s.word(owner + 0xC, owner + 0x20)
            s.emu.mem_write(owner + 0x20, struct.pack('<BIB', 0xB8, loaded, 0xC3))
            s.word(other + 0x14C, 1 if thrown else 0xFFFFFFFF)
            stream, reader = s.block(0x40), s.block(0x10)

            def load(payload):
                s.emu.mem_write(stream, payload)
                s.word(reader, stream)
                s.word(reader + 4, stream)
                s.word(reader + 8, len(payload))
                s.call(0x303F80, [reader, 0, 0], {UC_X86_REG_ECX: other + 0x10})
                assert s.read(reader + 4) == stream + len(payload)

            load(expected)
            assert s.cloud(other) == want
            assert save(other) == expected
            load(head)
            assert s.cloud(other) is None
            assert save(other) == head
    print('blast, full serialize and deserialize, save again, rollback with no smoke, spent and thrown: PASS')


def check_hits(data):
    def match(victim_team=1, feet=(4.0, -0.2, -6.0), alive=1, now=15_000, elapsed=50, tag=1):
        s = Smoke(data)
        thrower = s.player(1, 0, 2 * TOXIC)
        _, grenade = s.stack_of(thrower)
        s.word(grenade + 0x258, tag)
        s.word(grenade + 0x25C, 12_050)
        s.emu.mem_write(grenade + 0x260, struct.pack('<3f', 4.0, 0.0, -9.5))
        victim = s.player(2, victim_team, feet=feet, alive=alive)
        core, places = s.block(0x19000), s.block(0x100)
        for p in (thrower, victim):
            s.word(p + 0x120, core)
        s.word(core + 0x18458, places)
        s.word(core + 0x1845C, places + 3 * 0x30)
        s.word(core + 0x18FD8, 0b110)
        s.word(places + 0x30, thrower)
        s.word(places + 0x60, victim)
        s.at(0x2DAAD3, 0x2DAAD8, {UC_X86_REG_EBX: victim, UC_X86_REG_EDI: now, UC_X86_REG_EBP: elapsed},
             stack=[0] * 16)
        return s, thrower, victim

    # Zone hits use the thrower for credit, without an initiator or source item.
    for team in (0, 1):
        s, thrower, victim = match(victim_team=team)
        assert len(s.hits) == 1, s.hits
        receiver, (time, attacker, part, kind, damage, piercing, initiator, source) = s.hits[0]
        dose = struct.unpack('<f', struct.pack('<I', damage))[0]
        assert (receiver, time, attacker, kind, piercing, initiator, source) == \
            (victim + 0x118, 15_000, thrower + 0x110, 4, 0, 0, 0), s.hits
        assert part == b'face' and abs(dose - 0.06 * 0.05) < 1e-7, (part, dose)
    for case in (dict(tag=2), dict(feet=(13.0, 0.0, -9.5)), dict(alive=0), dict(now=13_900)):
        s, *_ = match(**case)
        assert s.hits == [], (case, s.hits)
    print('the hits: a player on either team whose eyes are in the cloud takes the face, toxic, 0.06 a second x 50 ms, '
          'the thrower\'s place, no source item; outside, dead, before the cloud is full: none: PASS')


def check_forest_protection(data):
    """`smoke.anomaly_zones` (0x332833, where a hit with an owner reads the victim's damage zones): in
    a toxic cloud the hook leaves by its exit, where modifier 41 scales the damage."""
    SCALED, PLAIN = 0x33283C, 0x332874

    def reached(victim_team=1, feet=(4.0, -0.2, -6.0), now=15_000, zones=0, tag=1):
        s = Smoke(data)
        thrower = s.player(1, 0, 2 * TOXIC)
        _, grenade = s.stack_of(thrower)
        s.word(grenade + 0x258, tag)
        s.word(grenade + 0x25C, 12_050)
        s.emu.mem_write(grenade + 0x260, struct.pack('<3f', 4.0, 0.0, -9.5))
        victim = s.player(2, victim_team, feet=feet)
        s.emu.mem_write(victim + 0x2E4, bytes([zones]))
        core, places = s.block(0x19000), s.block(0x100)
        for p in (thrower, victim):
            s.word(p + 0x120, core)
        s.word(core + 0x18458, places)
        s.word(core + 0x1845C, places + 3 * 0x30)
        s.word(core + 0x18FD8, 0b110)
        s.word(places + 0x30, thrower)
        s.word(places + 0x60, victim)
        hit = s.block(0x80)
        s.word(hit + 0x3C, now)
        ends = []

        def stop(emu, address, *_):
            ends.append(address)
            emu.emu_stop()
        for at in (SCALED, PLAIN):
            s.emu.hook_add(UC_HOOK_CODE, stop, begin=at, end=at)
        s.emu.reg_write(UC_X86_REG_EAX, victim)
        s.emu.reg_write(UC_X86_REG_EBP, hit)
        s.emu.reg_write(UC_X86_REG_ESP, STACK - 0x400)
        s.emu.emu_start(0x332833, 0, count=2_000_000)
        assert s.emu.reg_read(UC_X86_REG_EAX) == victim
        return ends[0]

    assert reached() == SCALED and reached(victim_team=0) == SCALED
    for case in (dict(tag=2), dict(feet=(13.0, 0.0, -9.5)), dict(now=13_900), dict(now=12_050 + 26_000)):
        assert reached(**case) == PLAIN, case
    assert reached(feet=(13.0, 0.0, -9.5), zones=1) == SCALED
    print('Forest Protection: a hit with an owner on a player in a toxic cloud (an enemy\'s or its team\'s) goes to '
          'modifier 41 as in a damage zone; outside, before the cloud is full or after it is gone: the game\'s path: PASS')


def check_presentation(data):
    for ranks, green_wanted in ((2 * TOXIC + 2 * DENSE, True), (2 * DENSE, False)):
        s = Smoke(data)
        thrower = s.player(1, 0, ranks)
        _, grenade = s.stack_of(thrower)
        stock, green = s.block(0x400), s.block(0x400)
        s.word(grenade + 0x21C, stock)
        s.word(grenade + 0x26C, green)
        s.at(0x248908, 0x24890E, {UC_X86_REG_ESI: grenade})
        played = s.emu.reg_read(UC_X86_REG_EAX)
        assert played == (green if green_wanted else stock), (hex(played), hex(green), hex(stock))
        # the particle world's ticks of the played instance: still for 2 s, then paused 5.8 s
        paused, waited, frames = 0.0, 0.0, 0
        dt = 1 / 30
        while frames < 600:
            s.at(0x35DAF5, 0x35DAFC, {UC_X86_REG_EDI: played}, xmm=dt)
            if s.read(played + 0x302, 1)[0]:
                paused += dt
            elif paused == 0:
                waited += dt
            frames += 1
        assert abs(waited - 2.0) <= 2 * dt and abs(paused - 5.8) <= 2 * dt, (waited, paused)
        assert s.read(played + 0x302, 1)[0] == 0
    print('the presentation: the green instance for Toxic Smoke, the stock one otherwise; Dense Smoke 2 holds '
          'the playing instance still from 2 s for 5.8 s, then resumes it: PASS')


def check_particle_gate(data):
    s = Smoke(data)
    site = 0x35DAF5
    assert s.read(site, 1)[0] == 0xE9
    entry = (site + 5 + s.read(site + 1)) & 0xFFFFFFFF
    # The generated stub calls machine_save after aligning ESP. The
    # shared routine can now take a fast path without executing FXSAVE.
    save = entry + bytes(s.emu.mem_read(entry, 64)).index(b'\x83\xe4\xf0\xe8') + 3
    saves = 0

    def saved(*_):
        nonlocal saves
        saves += 1

    s.emu.hook_add(UC_HOOK_CODE, saved, begin=save, end=save)

    def tick(instance, dt, *, active, paused):
        before = saves
        regs = {**hide.GAME, UC_X86_REG_EDI: instance}
        sp = s.at(site, site + 7, regs, xmm=dt)
        assert saves - before == int(active)
        assert s.read(instance + 0x302, 1)[0] == int(paused)
        assert bool(s.emu.reg_read(UC_X86_REG_EFLAGS) & 0x40) == (not paused)
        assert all(s.emu.reg_read(reg) == value for reg, value in regs.items())
        assert s.emu.reg_read(UC_X86_REG_ESP) == sp
        assert s.emu.reg_read(UC_X86_REG_XMM0) == f32(dt)

    def play(grenade):
        s.at(0x248908, 0x24890E, {UC_X86_REG_ESI: grenade})

    def destroy(grenade):
        s.at(0x2483F0, 0x2483F9, {UC_X86_REG_ECX: grenade})

    a, b, other = (s.block(0x400) for _ in range(3))
    tick(other, .1, active=False, paused=False)
    s.emu.mem_write(other + 0x302, b'\x01')
    tick(other, .1, active=False, paused=True)
    s.emu.mem_write(other + 0x302, b'\x00')
    _, first = s.stack_of(s.player(1, 0, DENSE))
    _, second = s.stack_of(s.player(2, 0, DENSE))
    s.word(first + 0x21C, a)
    s.word(second + 0x21C, b)
    play(first)
    play(second)
    tick(a, 2., active=True, paused=True)
    tick(other, .1, active=True, paused=False)
    destroy(first)
    assert s.read(a + 0x302, 1)[0] == 0
    tick(b, 2., active=True, paused=True)
    tick(b, 3., active=True, paused=False)
    tick(other, .1, active=False, paused=False)
    play(second)
    tick(b, 2., active=True, paused=True)
    destroy(second)
    assert s.read(b + 0x302, 1)[0] == 0
    tick(other, .1, active=False, paused=False)
    print('particle tick saves only during holds, including overlap, expiry, replay and destruction: PASS')


class Join(Smoke):
    CLIENT = 0x34000000
    RENDERER = 0x35000000
    CENTRE = (3.25, 4.0, -11.5)

    def __init__(self, data, age_ms, rank=0, green=True, tag=1):
        super().__init__(data)
        self.emu.mem_map(self.CLIENT, 0x200000)
        self.emu.mem_map(self.RENDERER, 0x201000)
        self.owner = self.player(1, 0, TOXIC + rank * DENSE)
        self.item, self.grenade = self.stack_of(self.owner)
        self.world, game = self.block(0x500), self.block(0x6000)
        self.s = self.block(0x400)
        self.grey = self.block(0x400)
        self.instance = self.s if green and tag == 1 else self.grey
        arena, places = self.block(0x1A000), self.block(0x100)
        self.core = arena + 0x1F8
        self.word(self.CLIENT + 0x1F1C40, arena)
        self.word(self.core + 0x18458, places)
        self.word(self.core + 0x1845C, places + 2 * 0x30)
        self.word(self.core + 0x18FD8, 2)
        self.word(self.core + 0x18FC0, 12050 + age_ms)
        self.word(self.core + 0x18FE4, 3)
        self.word(self.owner + 0x120, self.core)
        self.word(places + 0x30, self.owner)
        self.word(self.world + 4, self.world + 0x200)
        self.word(self.world + 0x9C, game)
        self.word(game + 0x5360, self.RENDERER)
        self.word(self.RENDERER + 0x200064, self.world + 0x100)
        self.word(self.grenade + 0x224, self.world)
        self.word(self.grenade + 0x21C, self.grey)
        self.word(self.grenade + 0x26C, self.s if green else 0)
        self.word(self.grenade + 0x154, 1)
        self.word(self.grenade + 0x258, tag)
        self.word(self.grenade + 0x25C, 12050)
        self.emu.mem_write(self.grenade + 0x260, struct.pack('<3f', *self.CENTRE))
        self.word(self.instance + 0xD0, 1)
        self.plays = []
        self.emu.hook_add(UC_HOOK_CODE, self.play, begin=0x22660, end=0x22660)
        # Native allocation and burst code, with only the backing store,
        # timer, allocator guard and scene submission stubbed.
        self.slab = self.block(0x100)
        self.word(0x870158, self.slab + 0x10)
        self.word(0x8700CC, self.slab + 0x20)
        self.emu.mem_write(self.slab + 0x10, bytes.fromhex('b8 01 00 00 00 c2 04 00'))
        self.emu.mem_write(self.slab + 0x20, bytes.fromhex('c2 04 00'))
        self.emu.mem_write(0xE0A60, bytes.fromhex('c2 04 00'))
        self.emu.mem_write(0x420789, bytes.fromhex('31 c0 c3'))
        self.emu.hook_add(UC_HOOK_CODE, self.allocate, begin=self.slab, end=self.slab)

    def allocate(self, emu, *args):
        sp = emu.reg_read(UC_X86_REG_ESP)
        assert self.read(sp + 4) == 0x17C
        emu.reg_write(UC_X86_REG_EAX, self.block(0x17C))
        emu.reg_write(UC_X86_REG_ESP, sp + 24)
        emu.reg_write(UC_X86_REG_EIP, self.read(sp))

    def play(self, emu, *args):
        sp = emu.reg_read(UC_X86_REG_ESP)
        renderer, scene, particle, first, second, actor, bones = [self.read(sp + 4 * i) for i in range(1, 8)]
        assert (renderer, scene) == (self.world + 0x100, self.world + 4)
        assert self.read(particle + 0xD0) == 2 and self.read(actor) == self.read(bones) == 0
        matrix = struct.pack('<16f', 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, *self.CENTRE, 1)
        assert self.read(first, 64) == self.read(second, 64) == matrix
        self.plays.append(particle)
        emu.reg_write(UC_X86_REG_ESP, sp + 32)
        emu.reg_write(UC_X86_REG_EIP, self.read(sp))

    def load(self):
        before = self.read(self.grenade + 0x258, 20)
        sp = self.at(0x27C116, 0x27C11B, {UC_X86_REG_EDI: self.CLIENT})
        assert sp == self.emu.reg_read(UC_X86_REG_ESP)
        assert not self.hits and self.read(self.grenade + 0x258, 20) == before

    def emitter(self, count, start, life, limit=100):
        definition, burst, emitter, pool = (self.block(0x500) for _ in range(4))
        self.emu.mem_write(burst, struct.pack('<fII', start, count, 0))
        self.word(definition + 0x140, burst)
        self.word(definition + 0x154, 1)
        self.word(definition + 0x160, f32(30))
        self.word(definition + 0x16C, 1)
        self.word(definition + 0x171, 1)
        self.emu.mem_write(definition + 0x80, struct.pack('<ff', 0., 1.))
        self.word(definition + 0x90, burst + 0x40)
        self.word(definition + 0x98, 1)
        self.emu.mem_write(burst + 0x40, struct.pack('<5fI', life, life, 0, 0, 0, 0))
        self.word(emitter + 0x1D0, self.instance)
        self.word(emitter + 0x1D8, pool)
        self.word(emitter + 0x1E8, definition)
        self.word(emitter + 0x220, f32(30))
        self.word(emitter + 0x228, 100)
        self.word(emitter + 0x1C8, pool)
        self.word(pool + 0x1B0, limit)
        self.word(pool + 0x108, pool + 0x300)
        self.word(pool + 0x310, self.slab)
        return emitter

    def seconds(self, at):
        return struct.unpack('<f', self.emu.mem_read(at, 4))[0]

    def count(self, emitter, expected, dt=0.01):
        self.call(0x35EA60, [f32(dt), 1], {UC_X86_REG_ECX: emitter})
        assert self.read(emitter + 0x20C) == expected, (self.read(emitter + 0x20C), expected)

    def update(self, emitter, n, age, elapsed, dt=0.01):
        self.at(0x35EEB0, 0x35F15B, {UC_X86_REG_ECX: emitter}, stack=[hide.SENTINEL, f32(dt), 1, f32(1)])
        assert abs(self.seconds(emitter + 0x1FC) - (elapsed + dt)) < .00001
        assert self.read(emitter + 0x1F0) == n
        card = self.read(emitter + 0x19C)
        for _ in range(n):
            assert card and abs(self.seconds(card + 0x150) - age) < .00001
            card = self.read(card + 0x128)
        assert not card

    def finish(self, age):
        self.word(self.instance + 0x2EC, f32(0.01))
        self.word(self.instance, self.instance + 0x100)
        self.at(0x35DB93, 0x35DB98, {UC_X86_REG_EDI: self.instance}, stack=[0, 0, hide.SENTINEL, f32(0.01)])
        assert abs(self.seconds(self.instance + 0x2EC) - (age + 0.01)) < .00001


def check_join(data):
    for age, rank, green, expected in ((-1, 0, True, False), (29200, 0, True, False),
                                       (32100, 1, True, False), (100, 0, False, True),
                                       (0, 0, True, True), (29199, 0, True, True)):
        s = Join(data, age, rank, green)
        s.load()
        s.load()
        assert s.plays == ([s.instance] if expected else []), (age, s.plays)
    # Even a grenade with both resources and a thrower with Toxic Smoke
    # must play the ordinary instance for an ordinary record.
    for rank, age, alive in ((0, 20_000, True), (0, 29_200, False), (1, 30_000, True)):
        s = Join(data, age, rank, tag=2)
        s.load()
        s.load()
        assert s.plays == ([s.grey] if alive else [])
        if alive:
            outer = s.emitter(50, .2, 29.)
            visual = 27.1 if rank else 20.
            s.count(outer, 50)
            s.update(outer, 50, visual - .2, visual)
            s.finish(visual)
    for reason in ('resync', 'empty', 'combat', 'unspent', 'played', 'departed', 'countdown', 'scene', 'resource'):
        s = Join(data, 5000)
        address, value = {'resync': (s.CLIENT + 0x1F1C60, 3), 'empty': (s.grenade + 0x258, 0),
                          'combat': (s.item + 0x2A8, f32(125.)), 'unspent': (s.grenade + 0x154, 0),
                          'played': (s.grenade + 0x232, 1), 'departed': (s.core + 0x18FD8, 0),
                          'countdown': (s.core + 0x18FE4, 4), 'scene': (s.world + 4, 0),
                          'resource': (s.grenade + 0x26C, 0)}[reason]
        s.word(address, value)
        if reason == 'resource':
            s.word(s.grenade + 0x21C, 0)
        s.load()
        assert not s.plays, reason
    print('first received world: one particle at saved position, no second play or simulated hit. Conditions and expiry: PASS')

    for ms, rank, visual in ((100, 0, .1), (250, 0, .25), (18000, 0, 18.), (27000, 0, 27.),
                             (3900, 1, 2.), (24900, 1, 22.)):
        s = Join(data, ms, rank)
        s.load()
        assert s.plays == [s.s]
        outer, core, flash = s.emitter(50, .2, 29.), s.emitter(5, 0, 25.), s.emitter(1, 0, .1)
        due = 50 if visual >= .2 else 0
        alive = 5 if visual < 25. else 0
        s.count(outer, due)
        s.count(core, alive)
        s.count(flash, 0)
        s.update(outer, due, max(0., visual - .2), visual)
        s.update(core, alive, visual, visual)
        s.update(flash, 0, 0, visual)
        s.finish(visual)
        s.count(outer, 0)
        s.count(core, 0)
        if ms == 3900:
            s.at(0x35DAF5, 0x35DAFC, {UC_X86_REG_EDI: s.instance}, xmm=.8)
            assert s.read(s.instance + 0x302, 1) == b'\x01'
            s.at(0x35DAF5, 0x35DAFC, {UC_X86_REG_EDI: s.instance}, xmm=.25)
            assert s.read(s.instance + 0x302, 1) == b'\x00'
    print('native budget and append: both burst times, no flash, old puff ages before colour, Dense pause remaining: PASS')

    # Each grenade owns its particle instance. A hold or restore
    # never survives destruction or a new ordinary blast at that address.
    for event in ('destroy', 'play'):
        s = Join(data, 10_000)
        s.load()
        assert s.plays == [s.s]
        if event == 'destroy':
            s.at(0x2483F0, 0x2483F9, {UC_X86_REG_ECX: s.grenade})
        else:
            s.at(0x248908, 0x24890E, {UC_X86_REG_ESI: s.grenade})
        s.count(s.emitter(50, .2, 29.), 0)
    s = Join(data, 18_000)
    s.load()
    # Other systems stay on their original timelines, even with an active
    # restore. A zero-delta frame does not consume any of the restore.
    spare = s.emitter(50, .2, 29.)
    s.word(spare + 0x1D0, s.grey)
    s.count(spare, 0)
    s.update(spare, 0, 0., 0.)
    small = s.emitter(50, .2, 29., limit=6)
    s.count(small, 0, dt=0.)
    s.update(small, 0, 0., 0., dt=0.)
    s.count(small, 50)
    s.update(small, 6, 17.8, 18.)
    s.finish(18.)
    # Once consumed, the gate must be inactive again. A new play of the
    # same instance is a normal play, even if the table has spare room.
    for site in (0x35EAB0, 0x35F0D8, 0x35DB93):
        entry = (site + 5 + s.read(site + 1)) & 0xFFFFFFFF
        assert s.read(entry, 3) == b'\x9c\x80\x3d'
        assert s.read(s.read(entry + 3), 1) == b'\0'
    s.count(s.emitter(50, .2, 29.), 0)
    print('join cleanup, ordinary replay, zero delta, other instances and a six-puff allocator cap: PASS')


def main():
    original = open(sys.argv[1], 'rb').read()
    patched, _ = base.build(original, 'section', open(base.default_bin('section'), 'rb').read(), None,
                            open(base.late_join_bin(), 'rb').read())
    patched = bytes(patched)
    check_tail(patched)
    check_blast_and_save(patched)
    check_hits(patched)
    check_forest_protection(patched)
    check_presentation(patched)
    check_particle_gate(patched)
    check_join(patched)


if __name__ == '__main__':
    main()
