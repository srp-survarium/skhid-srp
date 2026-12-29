#!/usr/bin/env python3
"""What the 0.26g exe sends the card for the shape of an `environment_probe` and of an `ambient_light`: its own code, from
the object's fields to the draw, run in Unicorn.

    python check_light_shapes_026g.py <original survarium.exe> [<values.json>]

`ao-bake` (`probes.rs`, `lights.rs`) works a light's reach out by these values, and its tests hold what the game's programs
make of them. An object is made at the fields its loader fills (0x28F3B0, 0x2907A0), then these run, whole: `insert`
(0x28FFD0, 0x290930), the light's `set_properties` (0x1C36F0, 0x1C4720) and the draw (0x180B54, 0x181660). Read off are
the matrix the mesh is drawn with (`set_w`, 0x149D10) and the program's constants, by the names the stage's constructor
gives its handles (0x17F4F0). With a second argument they are written there.
"""
import json
import math
import re
import struct
import sys

from unicorn.x86_const import UC_X86_REG_EAX, UC_X86_REG_EBX, UC_X86_REG_ECX, UC_X86_REG_EIP, UC_X86_REG_ESI, UC_X86_REG_ESP
from unicorn import UC_HOOK_CODE, UC_PROT_ALL

import check_probe_tiers_026g as tiers
from check_probe_tiers_026g import (BIG, CBDATA, CBUF, CTX, DEVICE, GEN, HANDLES, HEAP, LAYOUT, LIST, MASK_TRANSFORM,
                                    SP, STAGE, STUBS, TABLE, check)

OBJECT, OWNER, WORLD, RETURN = HEAP + 0x180000, HEAP + 0x190000, 0x36000000, STUBS + 0x100
PROBE_INSERT, PROBE_UPDATE, PROBE_SET, PROBE_SET_END = 0x28FFD0, 0x23300, 0x1C36F0, 0x1C373A
AMBIENT_INSERT, AMBIENT_UPDATE, AMBIENT_SET, AMBIENT_SET_END = 0x290930, 0x23A70, 0x1C4720, 0x1C4753
AMBIENT_DRAW, DRAW_INDEXED, HANDLES_FROM, HANDLES_TO = 0x181660, 0x3C8CB0, 0x17F8AE, 0x1800CD
VIEW = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, -3.0, 5.0, 11.0, 1.0]  # from the world, for row vectors
TIE = 0.0625                                  # the game's chance, 0 to 0.1 m: one value here


def matrix(angles, scale, place):
    """An object's matrix for row vectors: its scale, then Rx Ry Rz, then its place."""
    (sx, sy, sz), (cx, cy, cz) = map(math.sin, angles), map(math.cos, angles)
    turns = ([[1, 0, 0], [0, cx, -sx], [0, sx, cx]], [[cy, 0, sy], [0, 1, 0], [-sy, 0, cy]], [[cz, -sz, 0], [sz, cz, 0], [0, 0, 1]])
    m = [[float(i == j) for j in range(3)] for i in range(3)]
    for turn in turns:
        m = [[sum(row[k] * turn[k][j] for k in range(3)) for j in range(3)] for row in m]
    return [x * s for row, s in zip(m, scale) for x in (*row, 0.0)] + [*place, 1.0]


class Shapes(tiers.Frame):
    def __init__(self, data):
        super().__init__(data)
        self.emu.mem_map(WORLD, 0x210000, UC_PROT_ALL)
        self.meshes, self.taken = [], None
        for at in (PROBE_UPDATE, AMBIENT_UPDATE):
            self.emu.hook_add(UC_HOOK_CODE, self.update, begin=at, end=at)

    def floats(self, at, count):
        return list(struct.unpack(f"<{count}f", self.emu.mem_read(at, 4 * count)))

    def geometry(self, emu, *_):
        if emu.reg_read(UC_X86_REG_EIP) == MASK_TRANSFORM:
            self.meshes.append(self.floats(emu.reg_read(UC_X86_REG_EAX), 16))
        super().geometry(emu)

    def update(self, emu, address, *_):
        """What `insert` hands the renderer: the properties, its last argument."""
        self.taken = self.u32(emu.reg_read(UC_X86_REG_ESP) + (16 if address == PROBE_UPDATE else 12))
        emu.emu_stop()

    def call(self, at, end, registers=(), arguments=()):
        self.emu.reg_write(UC_X86_REG_ESP, SP)
        self.emu.mem_write(SP, struct.pack(f"<{1 + len(arguments)}I", RETURN, *arguments))
        for register, value in registers:
            self.emu.reg_write(register, value)
        self.emu.emu_start(at, end, count=100_000)

    def insert(self, insert, fields):
        """The properties `insert` makes of an object with `fields` ((offset, format, values))."""
        emu = self.emu
        emu.mem_write(OBJECT, bytes(0x1000))
        self.u32(OBJECT + 0x108, WORLD)
        self.u32(WORLD + 0x9C, WORLD + 0x1000)
        self.u32(WORLD + 0x1000 + 0x5360, WORLD + 0x8000)
        self.u32(OBJECT + 0x150, OBJECT + 0x800)          # a probe's empty texture name (begin, end)
        self.u32(OBJECT + 0x154, OBJECT + 0x800)
        for offset, form, values in fields:
            emu.mem_write(OBJECT + offset, struct.pack("<" + form, *values))
        self.taken = None
        self.call(insert, RETURN, [(UC_X86_REG_ECX, OBJECT)])
        assert self.taken, "insert did not hand its properties on"
        return bytes(emu.mem_read(self.taken, 0x380))

    def make_probe(self, at, geometry, shape, *_):
        emu = self.emu
        properties = self.insert(PROBE_INSERT, [
            (0x110, "16f", matrix(shape["angles"], shape["scale"], shape["place"])), (0x3E0, "I", [2]), (0x3E8, "I", [geometry]),
            (0x3EC, "4f", [shape["radius"], 1.0, 1.0, shape["side"]]), (0x3FD, "3B", [1, shape["smart"], 1])])
        emu.mem_write(OWNER, properties)
        emu.mem_write(at, bytes(0x1000))
        for properties in (OWNER, at + 4):                # the names of its textures (begin, end): none
            for name in (properties + 0x10, properties + 0x120):
                emu.mem_write(name, struct.pack("<2I", properties + 0x800, properties + 0x800))
        self.f32(at + 0x380, TIE)
        self.call(PROBE_SET, PROBE_SET_END, arguments=[at, OWNER])
        self.u32(at + 0x35C, 7)
        return TIE

    def probe(self, geometry, **shape):
        self.meshes = []
        (mask, light, *_) = self.run([(geometry, shape, None, None)], tiers.MARKER_NATIVE)[1]
        assert len(self.meshes) == 1 and mask[1] == tiers.MASK != light[1]
        names = ("world_to_outer_probe", "outer_cube_side_sizes", "inner_cube_side_sizes", "probe_location", "inner_radius", "light_range")
        read = {name: struct.unpack_from(f"<{LAYOUT[name][2] // 4}f", light[4], LAYOUT[name][1]) for name in names}
        return {"mesh": self.meshes[0], **{name: list(values) for name, values in read.items()}}

    def handles(self):
        """The stage's handles by name: what its constructor pushes, and where it keeps what it is given back."""
        code = bytes(self.emu.mem_read(HANDLES_FROM, HANDLES_TO + 6 - HANDLES_FROM))
        found, name = {}, None
        for m in re.finditer(rb"\x68(....)|\x89\x83(....)", code, re.S):
            if m[1] and 0x9E0000 < (at := struct.unpack("<I", m[1])[0]) < 0xA10000:
                name = bytes(self.emu.mem_read(at, 64)).split(b"\0")[0].decode()
            elif m[2] and name:
                found[name], name = struct.unpack("<I", m[2])[0], None
        return found

    def ambient(self, geometry, angles, scale, place, radius, side, power, dot_normal, smart, intensity):
        emu = self.emu
        properties = self.insert(AMBIENT_INSERT, [
            (0x110, "16f", matrix(angles, scale, place)), (0x150, "I", [0xFFFFFF]),
            (0x158, "4f", [intensity, radius, power, side]), (0x168, "I", [geometry]),
            (0x16C, "4B", [1, dot_normal, smart, 0])])[:0x70]
        emu.mem_write(HEAP, bytes(0x100000))
        emu.mem_write(OWNER, bytes(0x1000))
        emu.mem_write(OWNER + 0x800, properties)
        self.f32(OWNER + 0xA0, TIE)
        self.call(AMBIENT_SET, AMBIENT_SET_END, arguments=[OWNER, OWNER + 0x800])
        for at, value in ((tiers.BACKEND_GLOBAL, DEVICE), (DEVICE + 0x2A3C, GEN), (DEVICE + 0x16E4, TABLE), (DEVICE + 0x2980, 4),
                          (TABLE + 0x310, TABLE + 0x100), (TABLE + 0x100, CBUF), (CBUF + 0x58, CBDATA), (CBUF + 0x5C, 0x1000),
                          (STAGE + 0x4, CTX), (LIST, LIST + 0x10), (LIST + 4, LIST + 0x14), (LIST + 0x10, OWNER)):
            self.u32(at, value)
        for i in range(89):                               # the effects, up to the first handle
            self.u32(STAGE + 0x10 + 4 * i, BIG + 0x10000)
        offsets = {}
        for i, (name, handle) in enumerate(self.handles().items()):
            size = 0x140 if "_to_" in name else 16
            emu.mem_write(HANDLES + 0x40 * i + 0x10, struct.pack("<HHHH", size, 1, 0, 64 * i))
            self.u32(HANDLES + 0x40 * i + 0x28, GEN)
            self.u32(STAGE + handle, HANDLES + 0x40 * i)
            offsets[name] = 64 * i
        emu.mem_write(CTX + 0x4E18, struct.pack("<16f", *VIEW))
        self.meshes, block = [], []

        def drawn(emu, *_):
            block.append(bytes(emu.mem_read(CBDATA, 0x1000)))
            emu.emu_stop()
        hook = emu.hook_add(UC_HOOK_CODE, drawn, begin=DRAW_INDEXED, end=DRAW_INDEXED)
        self.call(AMBIENT_DRAW, RETURN, [(UC_X86_REG_EAX, LIST)], [STAGE, 0])
        emu.hook_del(hook)
        assert len(self.meshes) == 1 and block, "no light drawn"
        read = lambda name, count: list(struct.unpack_from(f"<{count}f", block[0], offsets[name]))
        return {"mesh": self.meshes[0], "ambient_light_location_and_radius": read("ambient_light_location_and_radius", 4),
                "ambient_light_color_and_power": read("ambient_light_color_and_power", 4),
                "view_to_local": read("view_to_local", 16), "local_side_width": read("local_side_width", 3)}


def near(got, expected):
    return len(got) == len(expected) and all(abs(a - b) < 2e-5 * max(1.0, abs(b)) for a, b in zip(got, expected))


def back(row_vectors):
    """The way back of a matrix for row vectors, as the programs take it (transposed)."""
    a = [row_vectors[4 * i:4 * i + 3] for i in range(3)]
    cross = lambda u, v: [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]]
    dot = lambda u, v: sum(x * y for x, y in zip(u, v))
    whole = dot(a[0], cross(a[1], a[2]))
    rows = [[x / whole for x in cross(a[(i + 1) % 3], a[(i + 2) % 3])] for i in range(3)]
    return [x for row in rows for x in (*row, -dot(row, row_vectors[12:15]))] + [0.0, 0.0, 0.0, 1.0]


# Of Vector's day (`level_07/day_4`) and the Radar Station's evening (`v011w_level_03_evn/evening_4`), as in their files.
STILL, ONE = (0.0, 0.0, 0.0), (1.0, 1.0, 1.0)
PROBES = {
    "environment_probe(11)": dict(geometry=0, angles=STILL, scale=ONE, place=(-32.576, 8.028, -6.415), radius=5.7, side=0.5, smart=0),
    # Its side is wider than its radius: it has light to its middle, and is drawn.
    "door(6)": dict(geometry=0, angles=STILL, scale=(9.251, 5.842, 1.845), place=(-43.306, 21.09, -8.01), radius=3.1, side=3.7, smart=0),
    "environment_probe(13)": dict(geometry=1, angles=(0.0, 0.768, 0.0), scale=(13.577, 6.358, 13.707), place=(41.865, -1.345, -61.339),
                                  radius=18.6, side=2.3, smart=0),
    "door(15)": dict(geometry=1, angles=STILL, scale=(5.962, 2.701, 5.597), place=(-21.994, 22.995, 6.35), radius=6.8, side=0.5, smart=1),
}
AMBIENTS = {
    "ambient_light(1)": dict(geometry=0, angles=STILL, scale=ONE, place=(11.659, 11.609, -28.357), radius=10.5, side=0.5, power=1.0,
                             dot_normal=0, smart=0, intensity=1.0),
    "ambient_light(65)": dict(geometry=0, angles=STILL, scale=ONE, place=(10.911, 14.843, -6.414), radius=2.5, side=0.4, power=8.6,
                              dot_normal=0, smart=1, intensity=1.4),
    "ambient_light(66)": dict(geometry=0, angles=STILL, scale=ONE, place=(-1.467, 8.766, -3.179), radius=5.2, side=0.4, power=8.6,
                              dot_normal=1, smart=0, intensity=5.1),
    # Turned here: neither map has a turned one.
    "ambient_light(40)": dict(geometry=1, angles=(0.3, 0.768, -0.2), scale=(16.503, 5.874, 13.279), place=(40.341, 28.674, 19.404),
                              radius=6.7, side=3.0, power=3.6, dot_normal=0, smart=0, intensity=1.1),
    "ambient_light(74)": dict(geometry=1, angles=STILL, scale=(1.567, 1.66, 1.567), place=(0.975, 8.606, -4.024), radius=2.5, side=0.4,
                              power=4.0, dot_normal=0, smart=1, intensity=15.0),
}


def main():
    if len(sys.argv) < 2:
        sys.exit(__doc__)
    exe = Shapes(open(sys.argv[1], "rb").read())
    values = {}
    for name, shape in PROBES.items():
        got = values[name] = exe.probe(**shape)
        radius, side, place = shape["radius"] + TIE, shape["side"], shape["place"]
        if shape["geometry"] == 0:
            check(near(got["mesh"], matrix(STILL, (radius,) * 3, place)), f"{name}: the ball is drawn with its radius, {radius} m")
            check(near(got["light_range"] + got["inner_radius"] + got["probe_location"],
                       [0.98 * radius, radius - side - 0.05, *place]), f"{name}: it fades from {radius - side - 0.05:.4f} to {0.98 * radius:.4f} m")
        else:
            box = matrix(shape["angles"], shape["scale"], place)
            check(near(got["mesh"], box), f"{name}: the box is drawn as its object's matrix")
            check(near(got["world_to_outer_probe"], back(box)), f"{name}: a point's place in it, by that matrix")
            check(near(got["outer_cube_side_sizes"] + got["inner_cube_side_sizes"], [*shape["scale"], *(abs(x - side) for x in shape["scale"])]),
                  f"{name}: it fades over the last {side} m of each half length")
    for name, shape in AMBIENTS.items():
        got = values[name] = exe.ambient(**shape)
        radius, place = shape["radius"] + TIE, shape["place"]
        seen = [x + y for x, y in zip(place, VIEW[12:15])]
        if shape["geometry"] == 0:
            check(near(got["mesh"], matrix(STILL, (radius,) * 3, place)), f"{name}: the ball is drawn with its radius, {radius} m")
            check(near(got["ambient_light_location_and_radius"] + got["ambient_light_color_and_power"][3:], [*seen, radius, shape["power"]]),
                  f"{name}: its place before the eye, its radius and its power")
        else:
            box = matrix(shape["angles"], shape["scale"], place)
            check(near(got["mesh"], box), f"{name}: the box is drawn as its object's matrix")
            check(near(got["view_to_local"], back(box[:12] + seen + [1.0])), f"{name}: a point's place in it, by that matrix")
            check(near(got["local_side_width"], [shape["side"] / x for x in shape["scale"]]), f"{name}: it fades over the last {shape['side']} m")
    if len(sys.argv) > 2:
        json.dump({"tie": TIE, "view": VIEW, "probes": PROBES, "ambients": AMBIENTS, "values": values}, open(sys.argv[2], "w"), indent=1)
    sys.exit(bool(tiers.failed))


if __name__ == "__main__":
    main()
