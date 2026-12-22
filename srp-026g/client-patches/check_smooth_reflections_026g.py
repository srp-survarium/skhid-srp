#!/usr/bin/env python3
"""Patch 423. Run startup, both compilers and the opaque SSR stage in Unicorn.

    python check_smooth_reflections_026g.py <original survarium.exe>
"""
from pathlib import Path
import sys

from unicorn.x86_const import (UC_X86_REG_EAX as EAX, UC_X86_REG_ECX as ECX,
                               UC_X86_REG_ESI as ESI, UC_X86_REG_ESP as ESP)

import patch_026g as base
import check_hud_options_026g as options
from check_rain_v021d_026g import Machine, compile_stubs, run_compile, CONTEXT
from check_v011w_render_026g import POST_STAGE as STAGE, EFFECT, TARGET, GET_RT, stubs


def shaders(tech):
    return [e[4] for t in tech for e in t if e[0] == 'begin_pass']


def inputs(t):
    return [(e[2], e[3]) for e in t if e[0] == 'set_texture']


def compiles(stock, patched, active):
    for m in (stock, patched):
        compile_stubs(m)
    for cache in (1, 0):
        mask = run_compile(stock, 0x1CFD70, cache)
        native = run_compile(stock, 0x1D2D40, cache)
        for _ in range(2):
            surface = run_compile(patched, 0x1CFD70, cache)
            tech = run_compile(patched, 0x1D2D40, cache)
            if not active:
                assert surface == mask and tech == native
                continue
            assert shaders(surface) == ['smooth_mask', 'ssr_mask_env_probes_apply']
            assert surface[1:] == mask[1:] and inputs(surface[0]) == inputs(mask[0])
            assert shaders(tech) == ['smooth_trace', 'ssr_stencil_mask', 'smooth_resolve',
                                     'ssr_compose_result', 'smooth_depth'] + ['smooth_reduce'] * 5
            assert tech[1] == native[1] and tech[3] == native[3]
            assert inputs(tech[0]) == [('t_half', '$user$bright_pixels_2x'), ('t_quarter', '$user$bloom_4x'),
                                       ('t_eighth', '$user$bloom_8x'), ('t_depth_16x', '$user$bloom_16x'),
                                       ('t_depth_32x', '$user$bloom_32x'), ('t_depth_64x', '$user$bloom_64x')] + inputs(native[0])
            assert inputs(tech[2]) == inputs(native[2])
            sources = ['position', 'bright_pixels_2x', 'bloom_4x', 'bloom_8x', 'bloom_16x', 'bloom_32x']
            for t, name in zip(tech[4:], sources, strict=True):
                assert inputs(t) == [('t_source', '$user$' + name)]
                assert not any(e[0] in ('set_stencil', 'set_alpha_blend') for e in t)
                assert [e[1:4] for e in t if e[0] == 'begin_pass'] == [('ssr', 0, 0)]


def draw(m, active):
    reg = m.emu.reg_read
    stubs(m)
    m.w(STAGE + 4, CONTEXT)
    m.w(STAGE + 0x34, EFFECT)
    m.w(CONTEXT + 0x119C, TARGET)

    def target(sp):
        assert m.r(sp + 4) == CONTEXT
        addr = TARGET + 4 * reg(ECX)
        m.w(addr, m.r(addr) + 1)
        m.w(reg(EAX), addr)
        return 4, None

    def fill(sp):
        addr = m.r(sp + 4)
        assert m.r(addr) == 1
        m.w(addr, m.r(addr) - 1)
        return 4, ('fill', (addr - TARGET) // 4)

    m.stubs.update({GET_RT: target, 0x1B10E0: fill})
    for _ in range(2):
        m.events = []
        _, sp = m.run(0x1A7E92, {0x1A7E9B}, regs={ESI: STAGE})
        assert reg(ESP) == sp and reg(ESI) == STAGE and reg(EAX) == TARGET
        expected = []
        for i, index in enumerate([38, 40, 41, 42, 43, 44], 4):
            expected.extend([('apply_pass', True, i), ('fill', index)])
            assert not m.r(TARGET + 4 * index)
        assert m.events == (expected if active else []), m.events
        m.events = None


def main():
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    original = Path(sys.argv[1]).read_bytes()
    built, _ = base.build(original, "section", Path(base.default_bin("section")).read_bytes(), None,
                          Path(base.late_join_bin()).read_bytes())
    built = bytes(built)
    start, size = next((base.IMAGE_BASE + rva, vsize)
                       for name, rva, vsize, *_ in base.Headers(built).sections(built)
                       if name == base.ARENA_DATA_NAME)
    for cfg, active in [(b"r_lighting_quality 3\r\n", False), (b"srp_smooth_reflections off\r\n", False),
                        (b"srp_smooth_reflections on\r\n", True)]:
        startup = options.Run(built)
        kept, _ = startup.process_start(user_cfg=cfg)
        assert kept
        patched = Machine(built)
        patched.emu.mem_write(start, bytes(startup.emu.mem_read(start, size)))
        compiles(Machine(original), patched, active)
        draw(patched, active)
    print("ok reflection startup, mask, both effect compilation rounds and current-frame scratch targets")


if __name__ == '__main__':
    main()
