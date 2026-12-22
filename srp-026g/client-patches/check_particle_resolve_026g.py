"""Run 0.26g's visibility sort and lit resolve order in Unicorn (#4327).

Drive stage_particles::execute from the last append through its real split
and all three render_particle_entries calls. Stop just before list teardown.
The per-emitter count stub records each visit and returns zero primitives.
Only backend work and the CRT move in the sort are also stubbed.
"""
from itertools import product
from pathlib import Path
import struct
import sys

from unicorn.x86_const import (UC_X86_REG_EAX as EAX, UC_X86_REG_EBP as EBP,
                              UC_X86_REG_EDI as EDI, UC_X86_REG_ESI as ESI,
                              UC_X86_REG_ESP as ESP)
import check_rain_v021d_026g as rig
import patch_026g as base

STAGE = rig.HEAP + 0x400000
CONTEXT, TARGETS, EFFECT, BACKEND = (STAGE + n for n in (0x1000, 0x4000, 0xA000, 0x18000))
SP = rig.STACK + rig.STACK_SIZE // 2
ALL, NEAR, FAR = 0x2040, 0x5050, 0x8060
GUARD = b"stop"


def visibility(m):
    def move(sp):
        m.emu.mem_write(m.r(sp + 4), bytes(m.emu.mem_read(m.r(sp + 8), m.r(sp + 12))))
        return 0, None

    m.stubs[0x4226A0] = move
    q = STAGE + 0x30000
    for ds in ((4, 1, 16, 9), (3, 5, 5, 1, 4), tuple((i * 13) % 97 for i in range(97))):
        entries = [(i, float(d)) for i, d in enumerate(ds)]
        data = b"".join(struct.pack("<If", *e) for e in entries)
        end = q + len(data)
        m.emu.mem_write(q, data)
        m.run(0x1B9000, {rig.RET}, stack=(rig.RET, q, end, 0, 12, 0))
        m.run(0x1B90D0, {rig.RET}, {EAX: q, EDI: end}, stack=(rig.RET, 0))
        got = list(struct.iter_unpack("<If", m.emu.mem_read(q, len(data))))
        assert sorted(got) == entries and [d for _, d in got] == sorted(ds, reverse=True)


def check(m, patched, slot, lit):
    frame = bytearray(0xB070)
    rows = [struct.pack("<IfI", 0x40450000 + 4 * i, (len(lit) - i)**2,
                        0xBC3E6400 | flag) for i, flag in enumerate(lit)]
    frame[0x17] = any(lit)
    first = SP + ALL + 12
    struct.pack_into("<III", frame, ALL, first, first + 12 * len(rows), first + 0x3000)
    frame[ALL + 12:ALL + 12 + 12 * len(rows)] = b"".join(rows)
    for off in (ALL, NEAR, FAR):
        frame[off + 0x300C:off + 0x3010] = GUARD

    def emitter(sp):
        row = m.emu.reg_read(ESI)
        off = next(g for g in (ALL, NEAR, FAR) if SP + g + 12 <= row < SP + g + 0x300C)
        assert m.r(sp + 4) == m.r(row) and m.r(sp + 8) == CONTEXT + 0x54A4
        assert m.r(sp + 0x30) == (off == ALL)
        m.emu.reg_write(EAX, 0)
        return 8, (off, m.r(row))

    m.stubs[0x1647E0] = emitter
    m.stubs[0x3D7230] = lambda sp: (0, ("resolve", m.r(EFFECT + 0x5620)))
    m.stubs[0x11D950] = lambda sp: (28, None)
    m.stubs[0x132A90] = lambda sp: (4, None)
    m.w(STAGE + 4, CONTEXT)
    m.w(CONTEXT + 0x119C, TARGETS)
    m.w(0x2260490, BACKEND)
    m.w(STAGE + 0x1C, EFFECT)
    m.w(STAGE + 0x30, slot)
    m.events = []
    m.run(0x14C4E9, {0x14C81C}, {EBP: STAGE}, frame=bytes(frame))
    assert m.emu.reg_read(ESP) == SP and m.emu.reg_read(EBP) == STAGE

    # Only the ordinary stage has a resolve. Leave the stock partition intact elsewhere.
    choose = min if patched and slot == 1 else max
    pivot = choose((i for i, flag in enumerate(lit) if flag), default=-1)
    far = [i for i, flag in enumerate(lit) if not flag and i < pivot]
    near = [i for i, flag in enumerate(lit) if not flag and i > pivot]
    if not patched:
        far.reverse()
        near.reverse()
    expected = []
    for off, indices in ((FAR, far), (NEAR, near), (ALL, range(len(rows)))):
        if off == NEAR and any(lit) and slot == 1:
            expected.extend(("resolve", n) for n in (1, 5, 0))
        begin = SP + off + 12
        assert m.r(begin - 12) == begin and m.r(begin - 4) == begin + 0x3000
        assert m.r(begin - 8) == begin + 12 * len(indices)
        assert m.emu.mem_read(begin + 0x3000, 4) == GUARD
        if indices:
            actual = m.emu.mem_read(begin, 12 * len(indices))
            assert actual == b"".join(rows[i] for i in indices)
        expected.extend((off, struct.unpack_from("<I", rows[i])[0]) for i in indices)
    assert m.events == expected, (slot, len(lit), m.events[:8], expected[:8])


def main():
    original = Path(sys.argv[1]).read_bytes()
    built, _ = base.build(original, "section", Path(base.default_bin("section")).read_bytes(),
                          None, Path(base.late_join_bin()).read_bytes())
    cases = [v for k in range(6) for v in product((False, True), repeat=k)]
    cases.extend([(False,) * 1024, (True,) * 1024, (False, True) * 512,
                  (False,) * 1023 + (True,), (True,) + (False,) * 1022 + (True,),
                  (False,) * 1020 + (True, False, True, False),
                  (False, True, False, False, True) + (False,) * 1019])
    for patched, data in enumerate((original, bytes(built))):
        m = rig.Machine(data)
        visibility(m)
        for slot in (0, 1):
            for lit in cases:
                check(m, patched, slot, lit)
    print(f"Particle resolve OK. Native sort, split, resolve and draw visits for {2*len(cases)} cases per image.")


if __name__ == "__main__":
    main()
