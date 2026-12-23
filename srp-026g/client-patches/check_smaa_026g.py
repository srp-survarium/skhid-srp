#!/usr/bin/env python3
"""Patch 422. Run the menu, FXAA effect compiler and spatial AA draw in Unicorn.

    python check_smaa_026g.py <original survarium.exe>
"""
from pathlib import Path
import sys

from unicorn.x86_const import (UC_X86_REG_EAX as EAX, UC_X86_REG_EBP as EBP, UC_X86_REG_EBX as EBX,
                               UC_X86_REG_ECX as ECX, UC_X86_REG_EDI as EDI, UC_X86_REG_EDX as EDX,
                               UC_X86_REG_ESI as ESI, UC_X86_REG_ESP as ESP)

import patch_026g as base
from check_rain_v021d_026g import Machine, compile_stubs, run_compile, HEAP, RET, CONTEXT
from check_v011w_render_026g import POST_STAGE, EFFECT, TARGET, GET_RT, stubs


# The render options' global (`mov eax,[2260498h]`), which patch 422's gates read.
OPTIONS = 0x2260498


def menu(m, choices, places):
    """The row's labels in the list's order; the tab's load gives it the saved method's place
    (`places`, a method's value to its index) and Apply the method again."""
    # The command's variable is the render options' r_antialiasing_method, as in the game.
    item, command, options = HEAP + 0x300000, HEAP + 0x301000, HEAP + 0x392000
    value = options + 0xF0
    tab, items, local = HEAP + 0x303000, HEAP + 0x304000, HEAP + 0x305000
    m.w(OPTIONS, options)
    m.stubs = {0x260E90: lambda sp: (12, None)}
    _, sp = m.run(0x262861, {0x262877}, regs={EAX: item, EBX: HEAP})
    reg = m.emu.reg_read
    assert reg(EAX) == item and reg(ESP) == sp
    assert m.r(item + 0x1C) & 255 == len(choices)
    table = m.r(item + 0x18)
    assert [m.text(m.r(table + 4*i)) for i in range(len(choices))] == choices
    m.w(item + 8, command)
    m.w(command + 0x40, value)
    m.w(command + 0x10, 0xA06570)
    m.w(tab, items)
    m.w(items + 4, item)
    for method, place in places.items():
        m.w(value, method)
        m.run(0x261130, {RET}, regs={ECX: item}, stack=(RET,))
        # options_tab::initialize_data after the item's initialize: the item at index 1.
        m.run(0x26316F, {0x263174}, regs={EDI: tab, ESI: 1, EBP: local})
        assert bytes(m.emu.mem_read(item + 0x1D, 2)) == bytes([place, place]), (method, place)
        m.run(0x2612A6, {0x2612C3}, regs={ESI: item})
        assert reg(EDX) & 255 == method


def compiles(stock, patched):
    for m in (stock, patched):
        compile_stubs(m)
    for caching in (1, 0):
        native = run_compile(stock, 0x1D5A20, caching)
        for _ in range(2):
            tech = run_compile(patched, 0x1D5A20, caching)
            assert tech[:1] == native and len(tech) == 4
            for part, ps, bindings in zip(tech[1:], ['smaa_edge', 'smaa_weight', 'smaa_blend'], [
                [('t_frame_color', '$user$generic1', 0), ('t_position', '$user$position', 0)],
                [('t_edges', '$user$generic0', 0), ('t_area', 'engine/smaa_area', 1),
                 ('t_search', 'engine/smaa_search', 1)],
                [('t_frame_color', '$user$generic1', 0), ('t_blend', '$user$present', 0)],
            ], strict=True):
                assert [e[1:5] for e in part if e[0] == 'begin_pass'] == [('post_process_fxaa', 0, 0, ps)]
                assert [(e[2], e[3], e[4][-1]) for e in part if e[0] == 'set_texture'] == bindings


def draw(m, method, patched):
    options = HEAP + 0x392000
    reg = m.emu.reg_read
    m.w(options + 0xF0, method)
    m.w(OPTIONS, options)
    # SMAA 1x (3) and SMAA T2x (4) draw SMAA; T2x's frames take temporal AA's jitter, motion and resolve.
    smaa = patched and method in (3, 4)
    temporal = method == 2 or (patched and method == 4)
    end, _ = m.run(0x13D388, {0x13D391, 0x13D3B1}, regs={EAX: options})
    assert end == (0x13D391 if temporal else 0x13D3B1)
    # A frame whose motion target is read (temporal AA, SMAA T2x) clears it whatever else is set (patch 450).
    clears = patched and temporal
    end, _ = m.run(0x1B1E75, {0x1B1E7F, 0x1B1EB8}, regs={EAX: options})
    assert end == (0x1B1EB8 if clears else 0x1B1E7F)
    assert clears or reg(EDX) & 255 == int(temporal)
    m.w(POST_STAGE + 4, CONTEXT)
    m.w(POST_STAGE + 0xBC, EFFECT)
    m.w(POST_STAGE + 0xB4, EFFECT + 0x8000)
    _, sp = m.run(0x1B22EB, {0x1B2314}, regs={EDX: options}, frame=bytes([0xCC]) * 64)
    frame = bytes(m.emu.mem_read(sp, 64))
    assert frame[0x13] == int(temporal) and frame[0x15] == int(method == 1)
    assert frame[0x16] == (3 if smaa else int(method == 1))
    assert reg(EBX) & 255 == int(temporal)
    stubs(m)

    def target(sp):
        assert m.r(sp + 4) == CONTEXT
        m.w(reg(EAX), TARGET + reg(ECX))
        return 4, None

    m.stubs.update({GET_RT: target, 0x1B10E0: lambda sp: (4, ('fill', m.r(sp + 4) - TARGET))})
    m.events = []
    end, sp = m.run(0x1B2C7E, {0x1B2C95, 0x1B2D96}, regs={EBP: POST_STAGE}, frame=frame)
    assert reg(ESP) == sp and end == (0x1B2C95 if method == 1 else 0x1B2D96)
    assert reg(EBX) & 255 == int(smaa or method == 1)
    expected = []
    if smaa:
        for i, index in enumerate([55, 52, 55], 1):
            expected.extend([('apply_pass', True, i), ('fill', index)])
    assert m.events == expected, m.events
    m.events = None
    if end == 0x1B2D96:
        # Pick up after applying copy_rewrite and verify its actual source: SMAA's
        # generic0, with the temporal flag set too (T2x).
        end, _ = m.run(0x1B2DBA, {0x1B2DD2, 0x1B2DFC}, regs={EBP: POST_STAGE, EBX: reg(EBX)}, frame=frame)
        assert reg(ECX) == (55 if smaa else 56)


def main():
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    original = Path(sys.argv[1]).read_bytes()
    built, _ = base.build(original, "section", Path(base.default_bin("section")).read_bytes(), None,
                          Path(base.late_join_bin()).read_bytes())
    stock, patched = Machine(original), Machine(bytes(built))
    keys = ['st_options_off', 'st_options_fxaa', 'st_options_2taa']
    menu(stock, keys, {0: 0, 1: 1, 2: 2})
    # The menu's order: Off, FXAA, SMAA 1x, SMAA T2x, TAA; each command value at its place.
    menu(patched, ['st_options_off', 'st_options_fxaa', 'st_options_smaa', 'st_options_smaa_t2x', 'st_options_2taa'],
         {0: 0, 1: 1, 3: 2, 4: 3, 2: 4})
    compiles(stock, patched)
    for method in (0, 1, 2, 3, 4, 100, 4, 3, 1, 2, 0):
        draw(stock, method, False)
        draw(patched, method, True)
    print("ok SMAA menu and its order, compiler, sources, target order, AA switches and T2x's temporal gates")


if __name__ == '__main__':
    main()
