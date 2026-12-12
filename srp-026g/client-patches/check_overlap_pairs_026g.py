#!/usr/bin/env python3
"""Patch 371: bullet_physics_world::tick's pair loop, the built exe against the original.

python check_overlap_pairs_026g.py ORIGINAL

Both run the game's own code from the static capsule's set-up (0x7565C) to the loop's end
(0x7588C) on the same made-up controllers and kept feet: get_transform, from_bullet,
characters_overlap, segments_closer_than and set_transform are the exe's. Only atexit and
updateSingleAabb are stubs (the second records its object). Compared: every byte of every
controller and of the kept feet, and the order of the AABB updates. And, apart from the bytes:
every pair of two teams the original finds overlapping now reaches the body in the built exe.
"""
import math
import random
import struct
import sys
from pathlib import Path

from unicorn import UC_HOOK_CODE
from unicorn.x86_const import (UC_X86_REG_EAX, UC_X86_REG_EBP, UC_X86_REG_EDI, UC_X86_REG_EIP,
                               UC_X86_REG_ESP, UC_X86_REG_MXCSR)

import patch_026g as patch
from check_memory_defaults_026g import Machine

SETUP, LOOP_END = 0x7565C, 0x7588C
BODY, OVERLAP_NOW, RESOLVE = 0x7575E, 0x757BC, 0x757EE
ATEXIT, UPDATE_AABB = 0x421D91, 0x9FF40
HEAP = 0x60000000
CONTROLLER = 0x2C790
SLOT = 0x30000
LIST, KEPT, FRAME = HEAP, HEAP + 0x1000, HEAP + 0x8000
BODIES = HEAP + 0x10000
MOST = 16
STAND, CROUCH = (0.76, 1.8), (0.76, 1.1)
NAN, INF = float('nan'), float('inf')


def f32(*values):
    return struct.pack('<%df' % len(values), *values)


def rotation(q):
    """btMatrix3x3::setRotation's matrix (0x72A50) of a quaternion (x, y, z, w)."""
    x, y, z, w = q
    s = 2.0 / (x * x + y * y + z * z + w * w)
    xs, ys, zs = x * s, y * s, z * s
    return ((1 - (y * ys + z * zs), x * ys - w * zs, x * zs + w * ys),
            (x * ys + w * zs, 1 - (x * xs + z * zs), y * zs - w * xs),
            (x * zs - w * ys, y * zs + w * xs, 1 - (x * xs + y * ys)))


def yaw(angle):
    return rotation((0.0, math.sin(angle / 2), 0.0, math.cos(angle / 2)))


class Body:
    """One controller: where it is now, where its feet were before the step, its team and capsule."""

    def __init__(self, position, before=None, team=0, size=STAND, basis=None):
        self.position, self.team, self.size = position, team, size
        self.basis = basis or yaw(0.0)
        self.before = position if before is None else before
        self.rest = random.randbytes(CONTROLLER)

    def half_height(self):
        return struct.unpack('<f', f32(self.size[1] * 0.5))[0]

    def controller(self, world):
        width, height = self.size
        data = bytearray(self.rest)
        data[0x14:0x18] = struct.pack('<I', world)
        for row in range(3):
            data[0x80 + row * 0x10:0x90 + row * 0x10] = f32(*self.basis[row], 0.0)
        data[0xB0:0xC0] = f32(*self.position, 0.0)
        data[0x1D0:0x1E0] = f32(width * 0.5, (height - width) * 0.5, width * 0.5, 0.0)
        data[0x1F0:0x1F4] = struct.pack('<I', 1)
        data[0x2C781] = self.team
        return bytes(data)

    def kept(self):
        x, y, z = self.before
        rows = b''.join(f32(*self.basis[row], 0.0) for row in range(3))
        return rows + f32(x, y - self.half_height(), z, 0.0)


class Game(Machine):
    def __init__(self, data):
        super().__init__(data)
        self.uc.mem_map(HEAP, BODIES - HEAP + MOST * SLOT)
        self.guard = bytes(self.uc.mem_read(0xA264C80, 4))
        self.statics = bytes(self.uc.mem_read(0xA264440, 0x80))
        for address in (ATEXIT, UPDATE_AABB, BODY, OVERLAP_NOW, RESOLVE):
            self.uc.hook_add(UC_HOOK_CODE, self.visit, begin=address, end=address)

    def visit(self, uc, address, _size, _context):
        if address == ATEXIT:
            self.returned(0)
        elif address == UPDATE_AABB:
            self.updates.append((uc.reg_read(UC_X86_REG_EDI) - 0x70 - BODIES) // SLOT)
            self.returned(0)
        else:
            pair = tuple((self.read(FRAME - at) - BODIES) // SLOT for at in (0x28, 0x24))
            if address == BODY:
                self.bodies.append(pair)
            elif address == OVERLAP_NOW:
                if uc.reg_read(UC_X86_REG_EAX) & 0xFF:
                    places = [struct.unpack('<3f', uc.mem_read(BODIES + at * SLOT + 0xB0, 12)) for at in pair]
                    self.overlapping.append((pair, math.dist(*places)))
            else:
                self.resolved.append(pair)

    def tick(self, bodies, mxcsr):
        uc, count = self.uc, len(bodies)
        self.updates, self.bodies, self.overlapping, self.resolved = [], [], [], []
        uc.mem_write(0xA264C80, self.guard)
        uc.mem_write(0xA264440, self.statics)
        uc.mem_write(HEAP, bytes(BODIES - HEAP))
        for index, body in enumerate(bodies):
            uc.mem_write(BODIES + index * SLOT, body.controller(0x5000 + index))
            self.word(LIST + index * 4, BODIES + index * SLOT)
            uc.mem_write(KEPT + index * 0x40, body.kept())
        for at, value in ((0x40, KEPT), (0x34, LIST), (0x18, count), (0x10, 0x77770000)):
            self.word(FRAME - at, value)
        uc.reg_write(UC_X86_REG_EBP, FRAME)
        uc.reg_write(UC_X86_REG_ESP, FRAME - 0x400)
        uc.reg_write(UC_X86_REG_EDI, count)
        uc.reg_write(UC_X86_REG_MXCSR, mxcsr)
        uc.emu_start(SETUP, LOOP_END, count=4_000_000)
        assert uc.reg_read(UC_X86_REG_EIP) == LOOP_END
        assert uc.reg_read(UC_X86_REG_ESP) == FRAME - 0x400
        state = [bytes(uc.mem_read(BODIES + index * SLOT, CONTROLLER)) for index in range(count)]
        return state, bytes(uc.mem_read(KEPT, count * 0x40)), self.updates


def pairs_at_distances():
    """Two bodies a set distance apart in a set direction, every mix of teams, capsules and past."""
    random.seed(371)
    cases = []
    directions = ((1, 0, 0), (0, 1, 0), (0, -1, 0), (0, 0, 1), (0.6, 0.8, 0), (0.6, -0.8, 0),
                  (0.577, 0.577, 0.577), (0.7, -0.1, 0.7))
    distances = (0.0, 0.3, 0.75, 0.76, 0.77, 0.99, 1.0, 1.01, 1.1, 1.11, 1.12, 1.35, 1.36, 1.5,
                 1.99, 1.999999, 2.0, 2.000001, 2.01, 2.5, 4.0, 50.0)
    for origin in ((0.0, 0.0, 0.0), (-312.25, 14.5, 871.125), (4000.0, -3.0, -4000.0)):
        for direction in directions:
            for distance in distances:
                there = tuple(o + d * distance for o, d in zip(origin, direction))
                for teams in ((1, 1), (1, 2)):
                    for sizes in ((STAND, STAND), (STAND, CROUCH), (CROUCH, STAND), (CROUCH, CROUCH)):
                        for apart_before in (False, True):
                            away = tuple(c + 9.0 for c in there) if apart_before else None
                            turn = random.uniform(-math.pi, math.pi)
                            cases.append([Body(origin, None, teams[0], sizes[0], yaw(turn)),
                                          Body(there, away, teams[1], sizes[1], yaw(-turn))])
    return cases


def crowds(count):
    """Up to 16 bodies in one small room: chains of pairs, a body moved back and met again."""
    random.seed(3690)
    cases = []
    for _ in range(count):
        centre = [random.choice((0.0, 80.0, -2500.0, 60000.0)) + random.uniform(-1, 1) for _ in range(3)]
        room = random.choice((0.6, 1.5, 3.0, 6.0))
        teams = random.choice((1, 2, 2, 3, 16))
        tilted = random.random() < 0.3
        bodies = []
        for _ in range(random.randint(2, MOST)):
            position = tuple(c + random.uniform(-room, room) * scale
                             for c, scale in zip(centre, (1.0, 0.4, 1.0)))
            before = random.choice((None, tuple(c + random.uniform(-2, 2) for c in position)))
            basis = (rotation([random.gauss(0, 1) for _ in range(4)]) if tilted
                     else yaw(random.uniform(-math.pi, math.pi)))
            bodies.append(Body(position, before, random.randrange(teams),
                               random.choice((STAND, CROUCH)), basis))
        cases.append(bodies)
    return cases


def odd_floats():
    """Positions and bases no match has: NaN, infinities, the largest floats, denormals."""
    values = (NAN, INF, -INF, 3.0e38, -3.0e38, 1.0e30, 2097152.25, 16777216.0, 1.0e-40, -0.0)
    cases = []
    for value in values:
        for axis in range(3):
            for other in (0.0, 1.0, value):
                first = tuple(value if at == axis else 0.5 for at in range(3))
                second = tuple(other if at == axis else 0.5 for at in range(3))
                cases.append([Body(first, (0.0, 0.0, 0.0), 1), Body(second, (9.0, 9.0, 9.0), 2)])
                cases.append([Body(second, (0.0, 0.0, 0.0), 1), Body(first, (9.0, 9.0, 9.0), 2)])
    for value in (NAN, INF):
        for row in range(3):
            basis = tuple(tuple(value if at == row else c for c in line)
                          for at, line in enumerate(yaw(0.3)))
            for distance in (0.5, 3.0):
                cases.append([Body((0.0, 0.0, 0.0), (5.0, 0.0, 0.0), 1, STAND, basis),
                              Body((distance, 0.0, 0.0), (9.0, 0.0, 0.0), 2)])
    return cases


def main():
    stock = Path(sys.argv[1]).read_bytes()
    built, _ = patch.build(stock, 'section', Path(patch.default_bin('section')).read_bytes(),
                           late_join=Path(patch.late_join_bin()).read_bytes())
    original, candidate = Game(stock), Game(built)
    totals = dict(cases=0, pairs=0, bodies=0, overlapping=0, resolved=0)
    farthest = 0.0
    for cases in (pairs_at_distances(), crowds(400), odd_floats()):
        for bodies in cases:
            for mxcsr in (0x1F80, 0x9FC0):
                was = original.tick(bodies, mxcsr)
                now = candidate.tick(bodies, mxcsr)
                assert was == now, 'the controllers, the kept feet or the AABB updates differ'
                count = len(bodies)
                assert len(original.bodies) == count * (count - 1) // 2
                assert candidate.resolved == original.resolved
                reached = set(candidate.bodies)
                for pair, gap in original.overlapping:
                    if bodies[pair[0]].team != bodies[pair[1]].team:
                        assert pair in reached, pair
                    farthest = max(farthest, gap)
                assert reached <= set(original.bodies)
                totals['cases'] += 1
                totals['pairs'] += len(original.bodies)
                totals['bodies'] += len(candidate.bodies)
                totals['overlapping'] += len(original.overlapping)
                totals['resolved'] += len(original.resolved)
    assert totals['resolved'] and totals['bodies'] < totals['pairs'] and farthest < 1.5
    print('PASS: %(cases)d ticks, %(pairs)d pairs: the same bytes and AABB updates; the built exe ran '
          'the body for %(bodies)d, the original found %(overlapping)d overlapping and moved %(resolved)d '
          'back' % totals)
    print('the farthest two positions the original found overlapping: %.3f m (the reject is over 2 m)' % farthest)


if __name__ == '__main__':
    main()
