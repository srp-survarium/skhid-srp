#!/usr/bin/env python3
"""Exercise the installed two-pair glass passes in the 0.26g renderer."""
from collections import Counter
from pathlib import Path
import struct
import sys

from unicorn.x86_const import (UC_X86_REG_EAX as EAX, UC_X86_REG_EBX as EBX,
                               UC_X86_REG_EBP as EBP, UC_X86_REG_ECX as ECX,
                               UC_X86_REG_EDI as EDI, UC_X86_REG_ESI as ESI,
                               UC_X86_REG_EIP as EIP, UC_X86_REG_ESP as ESP)
import check_rain_v021d_026g as rig
import patch_026g as base

(DEVICE, D3D, IMMEDIATE, COLOUR, DEPTH, ORIGINAL, OLD0, OLD1, BACK, TEX0, TEX1,
 RTV0, RTV1, SRV0, SRV1, MINIMUM) = (rig.HEAP + 0x400000 + i * 0x400 for i in range(16))
CALLER, BACKEND, FORWARD, LIGHTS, SCENE = (rig.HEAP + 0x420000 + 0x10000*i for i in range(5))
CONTEXT, VIEW, EFFECT = rig.HEAP + 0x480000, rig.HEAP + 0x490000, rig.HEAP + 0x500000
LIST = CALLER - 0x2318
SLOTS = LIST + 12
PANE = b"tiled/window/glass_tile"
VOSTOK = b"ported/v011e/tiled/window/glass_tile"
FACTORS = (1, 2, 3, 4)
MASK = 0xfffcfdef
REGULAR = (COLOUR, DEPTH, ORIGINAL, FACTORS, MASK, OLD0, OLD1)
WORLD_RETURN = 0x1ABD8D
FOREGROUND_RETURN = 0x1ABDA5


class Run(rig.Machine):
    def __init__(self, data, fail=None):
        super().__init__(data)
        self.methods = rig.STUBS + 0x100
        self.fail = fail
        self.refs = Counter()
        self.made, self.cleared, self.draws, self.bindings = [], [], [], []
        self.colour, self.depth, self.blend, self.factor, self.mask, *self.views = REGULAR
        self.size = (1367, 769)
        self.w(0x2260478, DEVICE)
        self.w(0x2260490, BACKEND)
        self.w(DEVICE + 0x180, IMMEDIATE)
        self.w(BACKEND + 0x29f0, 22)
        self.w(FORWARD + 4, CONTEXT)
        self.w(LIGHTS + 4, CONTEXT)
        self.w(CONTEXT + 0x119c, CONTEXT + 0x6000)
        self.w(CONTEXT + 0x4170, VIEW)
        self.w(CONTEXT + 0x416c, SCENE)
        self.w(SCENE + 0x9b7670, SCENE + 0x100)
        self.w(LIST, SLOTS)
        self.names_at = {}
        self.stubs[0x158870] = lambda sp: self.record(self.emu.reg_read(EAX))
        self.stubs[0x16b070] = lambda sp: self.record(self.emu.reg_read(ESI) - 0x100, 4)
        self.stubs[0x3d7230] = self.apply
        self.method(COLOUR, 0x1c, 2, lambda a: self.give(a[1], BACK))
        self.method(BACK, 0x28, 2, self.describe)
        self.method(BACK, 0xc, 2, lambda a: self.give(a[1], D3D))
        self.method(D3D, 0xa0, 2, lambda a: self.give(a[1], IMMEDIATE))
        self.method(D3D, 0x14, 4, self.texture)
        self.method(D3D, 0x1c, 4, lambda a: self.view(a, (SRV0, SRV1)))
        self.method(D3D, 0x24, 4, lambda a: self.view(a, (RTV0, RTV1)))
        self.method(D3D, 0x50, 3, self.minimum)
        self.method(IMMEDIATE, 0x30, 4, self.draw)
        self.method(IMMEDIATE, 0x164, 4, self.get_targets)
        self.method(IMMEDIATE, 0x84, 4, self.set_targets)
        self.method(IMMEDIATE, 0x16c, 4, self.get_blend)
        self.method(IMMEDIATE, 0x8c, 4, self.set_blend)
        self.method(IMMEDIATE, 0x124, 4, self.get_views)
        self.method(IMMEDIATE, 0x20, 4, self.set_views)
        self.method(IMMEDIATE, 0xc8, 3, self.clear)
        for obj in [D3D, IMMEDIATE, COLOUR, DEPTH, ORIGINAL, OLD0, OLD1, BACK, TEX0, TEX1,
                    RTV0, RTV1, SRV0, SRV1, MINIMUM]:
            self.method(obj, 8, 1, self.release)

    def state(self):
        return (self.colour, self.depth, self.blend, self.factor, self.mask, *self.views)

    def code(self, emu, address, size, data):
        if address == 0x1ab103:
            # One live call to render_forward_model. Stand in only for
            # geometry, constants and flush. Execute its actual draw tail.
            self.current = emu.reg_read(ESI)
            assert emu.reg_read(EBX) == FORWARD and self.state() == REGULAR
            for reg, value in [(EDI, BACKEND), (ESI, 12), (EBX, 37), (EIP, 0x1ab2eb)]:
                emu.reg_write(reg, value)
            return
        super().code(emu, address, size, data)

    def record(self, surface, pop=0):
        self.emu.reg_write(EAX, surface + 0x400)
        return pop, None

    def apply(self, sp):
        assert self.emu.reg_read(EAX) == EFFECT and self.r(EFFECT + 0x5620) == 0
        self.emu.reg_write(EAX, 1)
        return 0, None

    def method(self, obj, slot, count, fn):
        def call(sp):
            args = tuple(self.r(sp + 4 + 4*i) for i in range(count))
            assert args[0] == obj
            self.emu.reg_write(EAX, fn(args) or 0)
            return count * 4, None
        self.w(obj, obj + 0x10)
        self.w(obj + 0x10 + slot, self.methods)
        self.stubs[self.methods] = call
        self.methods += 16

    def give(self, slot, obj):
        if obj:
            self.refs[obj] += 1
        self.w(slot, obj)

    def release(self, a):
        self.refs[a[0]] -= 1
        assert self.refs[a[0]] >= 0, hex(a[0])

    def describe(self, a):
        self.emu.mem_write(a[1], struct.pack("<11I", *self.size, 1, 1, 26, 1, 0, 0, 0x28, 0, 0))

    def make(self, slot, obj):
        if obj == self.fail:
            return 0x80004005
        self.made.append(obj)
        self.give(slot, obj)

    def texture(self, a):
        assert not a[2] and self.words(a[1], 11) == (*self.size, 1, 1, 16, 1, 0, 0, 0x28, 0, 0)
        return self.make(a[3], TEX1 if self.refs[RTV0] else TEX0)

    def view(self, a, pair):
        assert not a[2] and self.refs[a[1]] == 1
        return self.make(a[3], pair[(TEX0, TEX1).index(a[1])])

    def minimum(self, a):
        assert self.words(a[1], 10) == (0, 0, 1, 2, 2, 4, 2, 2, 4, 3)
        return self.make(a[2], MINIMUM)

    def words(self, at, n):
        return tuple(self.r(at+4*i) for i in range(n))

    def get_targets(self, a):
        assert a[1] == 1
        self.give(a[2], self.colour)
        self.give(a[3], self.depth)

    def set_targets(self, a):
        assert a[1] == 1 and a[3] == DEPTH
        self.colour = self.r(a[2])

    def get_blend(self, a):
        self.give(a[1], self.blend)
        self.emu.mem_write(a[2], struct.pack("<4I", *self.factor))
        self.w(a[3], self.mask)

    def set_blend(self, a):
        self.blend, self.mask = a[1], a[3]
        self.factor = self.words(a[2], 4) if a[2] else (0x3f800000,) * 4

    def get_views(self, a):
        assert a[1:3] == (126, 2)
        for i, view in enumerate(self.views):
            self.give(a[3] + i*4, view)

    def set_views(self, a):
        assert a[1:3] == (126, 2)
        self.views = self.words(a[3], 2)
        self.bindings.append(self.views)

    def clear(self, a):
        assert self.words(a[2], 4) == (0x477fe000,) * 4
        self.cleared.append(a[1])

    def draw(self, a):
        assert a[1:] == (12, 11, 37)
        if self.colour != COLOUR:
            assert self.depth == DEPTH and self.blend == MINIMUM and self.mask == MASK
            assert tuple(self.views) == ((SRV1 if self.colour == RTV0 else SRV0), 0)
        else:
            assert self.state() == REGULAR
        self.draws.append((self.names_at[self.current], self.colour))

    def world(self, names, foreground=False):
        self.draws.clear()
        self.cleared.clear()
        self.w(LIST + 4, SLOTS + 4*len(names))
        for index, name in enumerate(names):
            instance = rig.HEAP + 0x540000 + 0x2000*index
            self.names_at[instance] = (name, index)
            surface, model = instance + 0x800, instance + 0x1000
            self.w(SLOTS + 4*index, instance)
            self.w(instance + 0x38, surface)
            self.w(instance + 0x3c, model)
            self.w(surface + 0x1c, surface + 0x100)
            material = PANE if name in ("early", "surface", "model", "off") else name
            self.emu.mem_write(surface + 0x214, material + b"\0")
            self.w(surface + 0x400 + 0x64, 0 if name == "off" else EFFECT)
            self.w(surface + 0x400 + 0xc, int(name == "early"))
            self.w(instance + 0x63, int(name == "surface"))
            self.w(model + 0x114, int(name == "model"))
        where = FOREGROUND_RETURN if foreground else WORLD_RETURN
        _, sp = self.run(0x1ab340, {where}, {EAX: LIST, EBP: CALLER},
                         (where, FORWARD, 0, int(foreground)))
        assert self.emu.reg_read(ESP) == sp + 16
        assert self.state() == REGULAR
        return self.draws

    def light(self, expected, foreground=False):
        self.bindings.clear()
        # Even with an empty list the native entry and common return both run.
        _, sp = self.run(0x192d10, {rig.RET}, stack=(rig.RET, LIGHTS, int(foreground)))
        assert self.emu.reg_read(ESP) == sp + 12 and self.state() == REGULAR
        assert self.bindings == ([(SRV0, SRV1), (OLD0, OLD1)] if expected else []), self.bindings

    def end(self):
        self.run(0x13ced0, {0x13ced6})

    def close(self):
        self.run(0x3cf650, {0x3cf657}, {ESI: FORWARD})
        assert self.state() == REGULAR and not +self.refs, self.refs


def main():
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    original = Path(sys.argv[1]).read_bytes()
    built, _ = base.build(original, "section", Path(base.default_bin("section")).read_bytes(),
                          None, Path(base.late_join_bin()).read_bytes())
    data = bytes(built)
    m = Run(data)
    other = b"tiled/window/glass"
    for names in [[], [other], ["surface", "model", "early", "off"]]:
        assert m.world(names) == ([((other, 0), COLOUR)] if names == [other] else [])
        assert not m.made and not m.cleared
    assert m.world(["surface"], True) == [(("surface", 0), COLOUR)] and not m.made
    names = [other, PANE, "early", VOSTOK, "off", "model", "surface"]
    expected = [((names[i], i), target) for target in [COLOUR, RTV0, RTV1]
                for i in ([0, 1, 3] if target == COLOUR else [1, 3])]
    assert m.world(names) == expected, m.draws
    assert m.cleared == [RTV0, RTV1] and len(m.made) == 7
    m.light(False, foreground=True)
    m.w(CONTEXT + 0x4170, VIEW + 0x100)
    m.light(False)
    m.w(CONTEXT + 0x4170, VIEW)
    m.light(True)
    m.light(False)
    assert m.world(names) == expected and len(m.made) == 7
    assert m.cleared == [RTV0, RTV1]
    m.end()
    m.light(False)
    m.size = (1920, 1080)
    assert m.world(names) == expected and len(m.made) == 14
    m.light(True)
    # Both LODs of the Vostok window use this one material. Ported
    # cutouts, other versions and suffix matches keep one ordinary draw.
    assert m.world([VOSTOK]) == [((VOSTOK, 0), t) for t in (COLOUR, RTV0, RTV1)]
    m.light(True)
    for skip in [b"ported/v011e/tiled/window/glass", b"ported/v021d/" + PANE, VOSTOK + b"_broken"]:
        assert m.world([skip]) == [((skip, 0), COLOUR)]
        m.light(False)
    m.world([PANE])
    m.world([])
    m.light(False)
    m.close()
    print("  ok world only, original and two ordered passes, blend/depth/PS state, same view, reuse, resize, expiry")
    for failure in (TEX0, SRV0, RTV0, TEX1, SRV1, RTV1, MINIMUM):
        m = Run(data, failure)
        assert m.world([PANE]) == [((PANE, 0), COLOUR)]
        assert not m.cleared and not +m.refs, (failure, m.refs)
        m.light(False)
        m.fail = None
        assert len(m.world([PANE])) == 3
        m.light(True)
        m.close()
    print("  ok all seven resource failures fall back, release every reference and retry")


if __name__ == "__main__":
    main()
