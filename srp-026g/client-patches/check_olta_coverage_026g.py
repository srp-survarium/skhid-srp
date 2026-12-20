#!/usr/bin/env python3
"""Patch 426. Run the installed albedo clear before the geometry draw in Unicorn."""
from pathlib import Path
import struct
import sys

from unicorn.x86_const import (UC_X86_REG_EBX as EBX, UC_X86_REG_ECX as ECX,
                               UC_X86_REG_EDX as EDX, UC_X86_REG_EDI as EDI, UC_X86_REG_ESI as ESI,
                               UC_X86_REG_EBP as EBP, UC_X86_REG_ESP as ESP)

from check_rain_v021d_026g import CONTEXT, HEAP, Machine, RET
import patch_026g as base

DEVICE, D3D, VTABLE = HEAP + 0x500000, HEAP + 0x501000, HEAP + 0x502000
TARGET, RTV = HEAP + 0x504000, HEAP + 0x505000


def clear(m):
    stage, frame, targets = HEAP + 0x510000, HEAP + 0x511000, HEAP + 0x512000
    params, normal = HEAP + 0x517000, HEAP + 0x518000
    m.w(stage + 4, CONTEXT)
    m.w(CONTEXT + 0x119C, targets)
    m.w(targets + 0x9F8, params)
    m.w(targets + 0x6D8, normal)
    m.w(0x2260478, DEVICE)
    m.w(DEVICE + 0x180, D3D)
    m.w(D3D, VTABLE)
    m.w(VTABLE + 0xC8, RET + 0x100)
    seen = []

    def clear_rtv(sp):
        assert m.r(sp + 4) == D3D
        seen.append((m.r(sp + 8), struct.unpack('<4f', m.emu.mem_read(m.r(sp + 12), 16))))
        return 12, None

    m.stubs = {RET + 0x100: clear_rtv}
    for target, view in ((TARGET, RTV), (0, RTV), (TARGET, 0), (TARGET, RTV + 16)):
        seen.clear()
        m.w(targets + 0x8B8, target)
        m.w(TARGET + 0x14, view)
        _, sp = m.run(0x177BEE, {0x177C4E}, {EBX: stage, EBP: frame, EDI: 0})
        assert seen == ([(view, (0., 0., 0., 1.))] if target and view else [])
        assert m.emu.reg_read(ESP) == sp - 4
        assert tuple(m.emu.reg_read(r) for r in (ECX, EDX, ESI)) == (normal, target, params)


def main():
    original = Path(sys.argv[1]).read_bytes()
    built, _ = base.build(original, "section", Path(base.default_bin("section")).read_bytes(),
                          None, Path(base.late_join_bin()).read_bytes())
    clear(Machine(bytes(built)))
    print("426 OK. Opaque albedo clear, unchanged targets, missing and replaced views.")


if __name__ == '__main__':
    main()
