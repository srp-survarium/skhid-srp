#!/usr/bin/env python3
"""Compare append_particles in stock and patched 0.26g.

Run the real material path loader and append loop on small in-memory
emitter definitions. Supply the four native initializers on the action
list. The allocator, clock, list locks and empty event callbacks are stubs.
"""
from pathlib import Path
import struct
import sys

from unicorn.x86_const import (UC_X86_REG_EAX as EAX, UC_X86_REG_EBP as EBP,
                              UC_X86_REG_EBX as EBX, UC_X86_REG_ESP as ESP,
                              UC_X86_REG_FPCW, UC_X86_REG_FPTAG)

import check_rain_v021d_026g as rig
import patch_026g as base

EMITTER = rig.HEAP + 0x400000
INSTANCE, BURST = EMITTER + 0x1000, EMITTER + 0x2000
ACTIONS, POOL = EMITTER + 0x3000, EMITTER + 0x10000
ORIGIN = (32.0, -2.0, 7.5)
SMOKE = "fx/explosions/smoke_grenade_no_light"
TOXIC = SMOKE + "_toxic"


def curve(m, header, points, values):
    m.emu.mem_write(header, struct.pack("<ff", 0.0, 1.0))
    m.w(header + 0x10, points)
    m.w(header + 0x18, len(values))
    for i, value in enumerate(values):
        m.emu.mem_write(points + 24 * i, struct.pack("<5fI", value, value, 0, 0, i, 0))


def actions(m, count):
    # Linked list of native actions. The domain has the grenade's shape
    # and transform, the other three have linear Random input curves.
    m.w(EMITTER + 0x128, ACTIONS)
    for i, init in enumerate((0x368E70, 0x36B1C0, 0x369EA0, 0x36A5D0)):
        a = ACTIONS + i * 0x400
        vtable = a + 0x200
        m.w(a, vtable)
        m.w(vtable + 12, init)
        m.w(vtable + 0x38, rig.STUBS + 0x50)
        m.w(a + 8, a + 0x400 if i != 3 else 0)
        m.w(a + 0x10, 1)
        if i == 0:
            domain = a + 0x18
            y, r, shape = (0.5, 1, 5) if count == 5 else (1.5, 8, 6)
            m.emu.mem_write(domain + 0x80, struct.pack("<9f", 0, y, 0, 0, 0, 0, 1, 1, 1))
            m.emu.mem_write(domain + 0xD8, struct.pack("<3f", 0, r, 2))
            m.w(domain + 0xE6, shape)
        else:
            sizes = (3.06125, 5.92261) if count == 5 else (3.62233, 6.57411)
            curve(m, a + 0x18, a + 0x280, (sizes, (0, 1), (-0.051, 0.059))[i - 1])
            m.w(a + 0xD8, 1)
            if i == 1:
                m.w(a + 0xE0, 1)


def append(m, name, count, life, seed, *, world=1, bursts=1, variance=0, limit=None, attempts=None):
    emu = m.emu
    emu.reg_write(UC_X86_REG_FPCW, 0x7F)
    emu.reg_write(UC_X86_REG_FPTAG, 0xFFFF)
    emu.mem_write(EMITTER, bytes(0x20000))
    emu.mem_write(rig.CFG, rig.relocated_config({"Material": name}, rig.CFG))
    m.run(0x3649F2, {0x364A6E}, {EBP: EMITTER, EBX: rig.CFG})
    assert m.text(EMITTER) == name
    m.w(EMITTER + 0x171, world)
    m.w(EMITTER + 0x154, bursts)
    m.w(EMITTER + 0x140, BURST)
    m.w(BURST + 4, count)
    m.w(BURST + 8, variance)
    curve(m, EMITTER + 0x80, BURST + 0x40, (life,))
    actions(m, count)
    m.w(INSTANCE + 0x1E8, EMITTER)
    m.w(INSTANCE + 0x20C, count if attempts is None else attempts)
    m.w(INSTANCE + 0x228, 100)
    emu.mem_write(INSTANCE + 0x0C, struct.pack("<16f", 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, *ORIGIN, 1))
    m.w(0xAA48F8, seed)
    m.w(0xA83DBC, seed * 101)
    made = []

    def allocate(sp):
        assert m.r(sp + 4) == 0x17C
        at = POOL + 0x200 * len(made)
        made.append(at)
        emu.reg_write(EAX, at)
        return 20, None

    def clock(sp):
        m.w(m.r(sp + 4), seed * 123 + len(made))
        emu.reg_write(EAX, 1)
        return 4, None

    def no_event(_):
        emu.reg_write(EAX, 0)
        return 0, None

    # Native allocate_particle enforces the pool cap and calls set_defaults.
    pool = BURST + 0x400
    m.w(INSTANCE + 0x1C8, pool)
    m.w(pool + 0x1B0, count if limit is None else limit)
    m.w(pool + 0x108, pool + 0x300)
    m.w(pool + 0x310, rig.STUBS + 0x40)
    m.w(0x870158, rig.STUBS + 0x30)
    m.w(0x8700CC, rig.STUBS + 0x60)
    m.stubs = {rig.STUBS + 0x40: allocate, rig.STUBS + 0x30: clock, rig.STUBS + 0x50: no_event,
               rig.STUBS + 0x60: lambda sp: (4, None), 0xE0A60: lambda sp: (4, None),
               0x420789: no_event}
    _, sp = m.run(0x35EBC0, {rig.RET}, stack=(rig.RET, INSTANCE, 0x3C888889))
    assert emu.reg_read(ESP) == sp + 12
    assert all(emu.reg_read(reg) == value for reg, value in rig.SAVED.items())
    assert len(made) == m.r(INSTANCE + 0x1F0) == m.r(INSTANCE + 0x178)
    node = m.r(INSTANCE + 0x19C)
    for address in made:
        assert node == address
        node = m.r(address + 0x128)
    assert not node
    return (m.r(0xAA48F8), m.r(0xA83DBC)), [bytes(emu.mem_read(a, 0x17C)) for a in made]


def main():
    original = Path(sys.argv[1]).read_bytes()
    built, _ = base.build(original, "section", Path(base.default_bin("section")).read_bytes(), None,
                          Path(base.late_join_bin()).read_bytes())
    stock, patched = rig.Machine(original), rig.Machine(bytes(built))
    for name in (SMOKE, TOXIC):
        for count, life in ((5, 25), (50, 29)):
            stable = None
            previous = None
            for seed in (17, 100, 71234567):
                args = name, count, life, seed
                initial, before = append(stock, *args)
                final, after = append(patched, *args)
                assert initial[0] != seed and initial[1] != seed * 101
                assert initial == final and len(after) == len(before) == count
                assert len(set(after)) == count and before != after
                if stable is None:
                    stable, previous = after, before
                else:
                    assert before != previous
                    assert after == stable
                for old, card in zip(before, after):
                    for i, j in ((0, 0x2C), (0x50, 0x74), (0x8C, 0x12C), (0x150, 0x174), (0x178, 0x17C)):
                        assert card[i:j] == old[i:j]
                    xyz = struct.unpack_from("<3f", card, 0x2C)
                    offset = struct.unpack_from("<3f", card, 0x38)
                    assert all(abs(local + origin - point) < 0.00001
                               for point, local, origin in zip(xyz, offset, ORIGIN))
                    assert card[0x38:0x44] == card[0x44:0x50]
                    assert card[0x138:0x144] == card[0x144:0x150]
                    assert struct.unpack_from("<f", card, 0x154)[0] == life
            for available in (0, count // 2, count - 1):
                _, subset = append(patched, name, count, life, 9331, limit=available)
                assert len(subset) == available
                for sent, expected in zip(subset, stable):
                    # The last allocated particle has no next link.
                    assert sent[:0x128] + sent[0x12C:] == expected[:0x128] + expected[0x12C:]
    for name, count, life, settings in (
        (SMOKE + "_other", 5, 25, {}), ("fx/explosions/flash", 1, 1, {}),
        ("fx/explosions/smoke_spone_no_light", 1, 0.46, {}), (SMOKE, 5, 29, {}),
        (TOXIC, 5, 25, {"world": 0}), (SMOKE, 5, 25, {"bursts": 2}),
        (SMOKE, 5, 25, {"variance": 1}), (TOXIC, 1, 25, {}),
    ):
        args = name, count, life, 100
        assert append(stock, *args, **settings) == append(patched, *args, **settings)
    print("Both bursts, both materials, varying RNG and clock, partial pools, world positions and unrelated particles OK")


if __name__ == "__main__":
    main()
