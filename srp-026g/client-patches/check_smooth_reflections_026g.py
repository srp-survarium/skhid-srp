#!/usr/bin/env python3
"""Patch 440. Run startup, both compilers and the opaque SSR stage in Unicorn.

    python check_smooth_reflections_026g.py <original survarium.exe>
"""
from pathlib import Path
import sys

from unicorn.x86_const import (UC_X86_REG_EAX as EAX, UC_X86_REG_EBP as EBP, UC_X86_REG_ECX as ECX,
                               UC_X86_REG_ESI as ESI, UC_X86_REG_ESP as ESP)

import patch_026g as base
import check_hud_options_026g as options
from check_rain_v021d_026g import Machine, compile_stubs, run_compile, CONTEXT, VIEW
from check_v011w_render_026g import POST_STAGE as STAGE, EFFECT, TARGET, GET_RT, stubs


def shaders(tech):
    return [e[4] for t in tech for e in t if e[0] == 'begin_pass']


def inputs(t):
    return [(e[2], e[3]) for e in t if e[0] == 'set_texture']


def with_shader(technique, name):
    return [(*e[:4], name, *e[5:]) if e[0] == 'begin_pass' else e for e in technique]


def compiles(stock, patched):
    for m in (stock, patched):
        compile_stubs(m)
    for cache in (1, 0):
        mask = run_compile(stock, 0x1CFD70, cache)
        native = run_compile(stock, 0x1D2D40, cache)
        for _ in range(2):
            surface = run_compile(patched, 0x1CFD70, cache)
            tech = run_compile(patched, 0x1D2D40, cache)
            assert surface == mask + [with_shader(mask[0], 'smooth_mask')], shaders(surface)
            # The normal trace and resolve retain all native bindings.
            # Both modes share one additive pass for local highlights.
            assert tech[0] == with_shader(native[0], 'high_light_trace')
            assert tech[1] == native[1]
            assert tech[2] == with_shader(native[2], 'high_light_resolve')
            compose = with_shader(native[3], 'high_light_compose')
            parameters, = (e for e in native[2] if e[0] == 'set_texture' and e[2] == 't_parameters')
            assert parameters[3] == '$user$surface_parameters'
            compose.insert(next(i for i, e in enumerate(compose) if e[0] == 'set_texture'), parameters)
            assert tech[3] == compose
            assert shaders(tech[4:]) == [
                'smooth_depth'] + ['smooth_reduce'] * 5 + ['smooth_trace', 'smooth_resolve'], shaders(tech)
            assert inputs(tech[-2]) == [('t_half', '$user$bright_pixels_2x'), ('t_quarter', '$user$bloom_4x'),
                                        ('t_eighth', '$user$bloom_8x'), ('t_depth_16x', '$user$bloom_16x'),
                                        ('t_depth_32x', '$user$bloom_32x'), ('t_depth_64x', '$user$bloom_64x')] + inputs(native[0])
            assert [e for e in tech[-2] if e[0] != 'set_texture'] == [
                e for e in with_shader(native[0], 'smooth_trace') if e[0] != 'set_texture']
            assert tech[-1] == with_shader(native[2], 'smooth_resolve')
            for t, name in zip(tech[4:-2], ['position', 'bright_pixels_2x', 'bloom_4x', 'bloom_8x', 'bloom_16x', 'bloom_32x'], strict=True):
                assert inputs(t) == [('t_source', '$user$' + name)]
                assert not any(e[0] in ('set_stencil', 'set_alpha_blend') for e in t)
                assert [e[1:4] for e in t if e[0] == 'begin_pass'] == [('ssr', 0, 0)]


def chooser(ui, render, span, name):
    """Run real Settings callbacks on the UI machine. Transfer only writes
    to shared arena data, keeping any in-flight renderer state intact."""
    start, size = span

    def apply(value):
        before = ui.emu.mem_read(start, size)
        answer, saves = ui.callback(name, value)
        assert saves == 1 and answer[0][2][2] == value, (saves, answer)
        after = ui.emu.mem_read(start, size)
        for i, (a, b) in enumerate(zip(before, after)):
            if a != b:
                render.emu.mem_write(start + i, bytes([b]))

    return apply


def draw(m, active, apply):
    reg = m.emu.reg_read
    stubs(m)
    m.w(STAGE + 4, CONTEXT)
    m.w(CONTEXT + 0x4170, VIEW)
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

    def select(start, end, expected):
        m.w(EFFECT + 0x5620, 0xAB)
        _, sp = m.run(start, {end}, regs={ESI: STAGE, EAX: EFFECT, EBP: 0})
        assert reg(ESP) == sp and reg(ESI) == STAGE and reg(EAX) == EFFECT
        assert m.r(EFFECT + 0x5620) == expected, (hex(start), m.r(EFFECT + 0x5620), expected)

    def mask(enabled):
        select(0x182838, 0x18283E, 2 if enabled else 0)

    def compose(enabled, mid=None):
        m.events = []
        _, sp = m.run(0x1A7E92, {0x1A7E9B}, regs={ESI: STAGE})
        assert reg(ESP) == sp and reg(ESI) == STAGE and reg(EAX) == TARGET
        expected = []
        for i, index in enumerate([38, 40, 41, 42, 43, 44], 4):
            expected.extend([('apply_pass', True, i), ('fill', index)])
            assert not m.r(TARGET + 4 * index)
        assert m.events == (expected if enabled else []), m.events
        m.events = None
        select(0x1A7FC8, 0x1A7FCE, 10 if enabled else 0)
        if mid:
            mid()
        select(0x1A8044, 0x1A804E, 11 if enabled else 2)

    for _ in range(2):
        mask(active)
        compose(active)
    if active:
        mask(True)
        m.w(VIEW + 0x1DE08, 12)
        compose(False)
        mask(True)
        m.w(CONTEXT + 0x4170, VIEW + 0x80000)
        compose(False)
        m.w(CONTEXT + 0x4170, VIEW)
    for _ in range(2):
        mask(active)
        apply("0" if active else "1")
        compose(active)
        mask(not active)
        compose(not active, lambda: apply("1" if active else "0"))
        mask(active)
        compose(active)
        compose(False)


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
        compiles(Machine(original), patched)
        startup.start()
        draw(patched, active, chooser(startup, patched, (start, size), "srp_smooth_reflections"))
    print("ok reflection startup, live Apply during mask and trace, both compiler rounds, view and frame changes")


if __name__ == '__main__':
    main()
