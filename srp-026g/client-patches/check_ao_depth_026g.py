#!/usr/bin/env python3
"""Check the AO call, shared renderer and effect compiler for patch 425.

    python3 check_ao_depth_026g.py <original survarium.exe>
"""
from pathlib import Path
import struct
import sys

from unicorn.x86_const import UC_X86_REG_EAX as EAX, UC_X86_REG_EBP as EBP, UC_X86_REG_ECX as ECX, UC_X86_REG_ESP as ESP

import patch_026g as base
from check_rain_v021d_026g import HEAP, CONTEXT, RET, Machine, compile_stubs, run_compile

STAGE, RENDERER, EFFECT, TEX, RT = (HEAP + 0x480000 + i*0x10000 for i in range(5))


def compiler(stock, patched):
    for m in (stock, patched):
        compile_stubs(m)
    for cache in [1, 0]:
        original = run_compile(stock, 0x139660, cache)
        assert [e[4] for t in original for e in t if e[0] == 'begin_pass'] == [
            'downsample_no_filtration', 'downsample']
        for _ in range(2):
            trial = run_compile(patched, 0x139660, cache)
            assert trial[:2] == original and len(trial) == 3
            assert trial[2] == [(*e[:4], 'ao_depth', e[5]) if e[0] == 'begin_pass' else e for e in original[1]]


def draw(m, index):
    m.w(STAGE + 4, CONTEXT)
    m.w(STAGE + 8, RENDERER)
    m.w(RENDERER + 0x2D0, EFFECT)
    m.w(TEX + 0x48, 1920)
    m.w(TEX + 0x4C, 1080)
    m.w(0x2260490, HEAP + 0x540000)
    reg = m.emu.reg_read

    def resource(esp, which, result):
        assert reg(ECX) == which and m.r(esp + 4) == CONTEXT
        m.w(reg(EAX), result)
        return 4, None

    def bind(esp):
        assert m.text(m.r(esp + 8)) == "t_base" and m.r(esp + 12) == TEX
        m.emu.reg_write(EAX, 1)
        return 12, None

    m.stubs = {
        0x1392E0: lambda sp: resource(sp, 9, TEX),
        0x11C1D0: lambda sp: resource(sp, 0, RT),
        0x5044B9: lambda _: (8, None),
        0x3D7230: lambda _: (0, ('apply', reg(EAX), m.r(EFFECT + 0x5620))),
        0x3D6960: bind,
    }
    # The AO call starts at the same place after skipping the position pass.
    m.events = []
    if index is None:
        m.run(0x17D987, {0x141812}, {EBP: STAGE})
    else:
        m.run(0x141700, {0x141812}, stack=[RET, RENDERER, RT, TEX, index])
    assert reg(EBP) == RENDERER
    sp = reg(ESP)
    assert m.r(sp + 0x30) == RT
    params = bytes(m.emu.mem_read(m.r(sp), 16))
    assert params == struct.pack('<4f', .5/1920, .5/1080, -.5/1920, -.5/1080)
    result, m.events = m.events, None
    return result


def main():
    original = Path(sys.argv[1]).read_bytes()
    code = Path(base.default_bin("section")).read_bytes()
    built, _ = base.build(original, "section", code, None, Path(base.late_join_bin()).read_bytes())
    stock, patched = Machine(original), Machine(bytes(built))
    compiler(stock, patched)
    for index in (0, 1):
        assert draw(stock, index) == draw(patched, index) == [('apply', EFFECT, index)]
    assert draw(stock, None) == [('apply', EFFECT, 1)]
    assert draw(patched, None) == [('apply', EFFECT, 2)]
    print('AO depth: both compiler modes twice, shared techniques unchanged, position 9 to RT 0, '
          'four offsets checked, technique 2 only on the AO call')


if __name__ == '__main__':
    main()
