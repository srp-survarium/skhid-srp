#!/usr/bin/env python3
"""Patch 427. Run the installed view creation, forward decals and post choices in Unicorn."""
from pathlib import Path
import struct
import sys

from unicorn.x86_const import (UC_X86_REG_EAX as EAX, UC_X86_REG_EBX as EBX, UC_X86_REG_ECX as ECX,
                               UC_X86_REG_EDX as EDX, UC_X86_REG_EDI as EDI, UC_X86_REG_ESI as ESI,
                               UC_X86_REG_EBP as EBP, UC_X86_REG_ESP as ESP)

import check_v011w_render_026g as weather
from check_rain_v021d_026g import CONTEXT, HEAP, Machine, OPTIONS_SLOT, OPTIONS, RET
import patch_026g as base

DEVICE, D3D, VTABLE = HEAP + 0x500000, HEAP + 0x501000, HEAP + 0x502000
RESOURCE, TARGET = HEAP + 0x503000, HEAP + 0x504000
RTV, SRV, STORED = HEAP + 0x505000, HEAP + 0x505100, HEAP + 0x505200
TYPELESS, UNORM, SRGB = 27, 28, 29


def views(m):
    frame = bytearray(0x100)
    for start, slot, fmt in ((0x1632D3, 13, TYPELESS), (0x1635E1, 32, UNORM)):
        for size in ((1280, 720), (1599, 899)):
            struct.pack_into('<II', frame, 0x88, *size)
            m.run(start, {0x1629A0}, frame=bytes(frame))
            sp = m.emu.reg_read(ESP)
            assert m.emu.reg_read(EDX) == slot
            assert (m.r(sp + 4), m.r(sp + 8), m.r(sp + 12)) == (fmt, *size)
        m.run(0x162910, {RET}, {EAX: fmt}, (RET,))
        assert m.emu.reg_read(EAX) == 4

    m.w(0x2260478, DEVICE)
    m.w(DEVICE + 0x17C, D3D)
    m.w(D3D, VTABLE)
    m.w(RESOURCE, VTABLE + 0x100)
    m.w(VTABLE + 0x14, RET + 0x500)

    def texture(sp):
        assert (m.r(sp + 4), m.r(sp + 12), m.r(sp + 16)) == (D3D, 0, TARGET + 0xC)
        desc = m.r(sp + 8)
        assert tuple(m.r(desc + i) for i in (0, 4, 16, 20, 32)) == (1599, 899, TYPELESS, 1, 0x28)
        m.w(m.r(sp + 16), RESOURCE)
        m.emu.reg_write(EAX, 0)
        return 16, None

    made = []

    def target_view(sp):
        assert (m.r(sp + 4), m.r(sp + 8)) == (D3D, RESOURCE)
        desc = m.r(sp + 12)
        made.append((m.r(sp + 16), [m.r(desc + i) for i in range(0, 20, 4)] if desc else None))
        m.emu.reg_write(EAX, 0)
        return 16, None

    m.stubs = {RET + 0x500: texture, RET + 0x100: target_view}
    m.w(VTABLE + 0x24, RET + 0x100)
    m.w(VTABLE + 0x1C, RET + 0x200)
    m.w(VTABLE + 0x11C, RET + 0x300)
    m.w(VTABLE + 0x128, RET + 0x400)

    # render_target::create with BindFlags D3D11_BIND_RENDER_TARGET |
    # D3D11_BIND_SHADER_RESOURCE: the albedo's two views, linear and as
    # stored; another target's one, of its own format.
    frame = bytearray(0x100)
    struct.pack_into('<I', frame, 0x1C, TARGET + 0xC)
    struct.pack_into('<I', frame, 0xAC, 1)
    m.w(TARGET + 0x28, TYPELESS)
    m.run(0x3D2199, {0x3D24D5}, {EBX: 1599, ESI: 899, EDI: TYPELESS, EBP: TARGET}, frame=bytes(12) + bytes(frame))
    assert made == [(TARGET + 0x10, [UNORM, 4, 0, 0, 0]), (TARGET + 0x14, [SRGB, 4, 0, 0, 0])]
    made.clear()
    m.w(TARGET + 0x28, UNORM)
    m.run(0x3D2452, {0x3D24D5}, {ECX: 0, EBP: TARGET}, frame=bytes(frame))
    assert made == [(TARGET + 0x14, None)]
    for fmt, linear in ((TYPELESS, 1), (UNORM, 0)):
        m.w(TARGET + 0x28, fmt)
        m.run(0x3D2555, {0x3D0D70}, {EBP: TARGET + 0x1C}, frame=bytes(frame))
        sp = m.emu.reg_read(ESP)
        assert [m.r(sp + i) for i in range(4, 24, 4)] == [RESOURCE, 0, 0, linear, 0]

    def get_type(sp):
        assert m.r(sp + 4) == RESOURCE
        m.w(m.r(sp + 8), 3)  # D3D11_RESOURCE_DIMENSION_TEXTURE2D
        return 8, None

    def get_desc(sp):
        assert m.r(sp + 4) == RESOURCE
        m.emu.mem_write(m.r(sp + 8), struct.pack('<11I', 1599, 899, 1, 1, TYPELESS, 1, 0, 0, 0x28, 0, 0))
        return 8, None

    def create_srv(sp):
        assert (m.r(sp + 4), m.r(sp + 8)) == (D3D, RESOURCE)
        desc = m.r(sp + 12)
        assert tuple(m.r(desc + i) for i in (0, 4, 8, 12)) == (SRGB, 4, 0, 1)
        m.w(m.r(sp + 16), SRV)
        m.emu.reg_write(EAX, 0)
        return 16, None

    m.stubs = {RET + 0x200: create_srv, RET + 0x300: get_type, RET + 0x400: get_desc}
    m.run(0x3D0B80, {RET}, {ESI: RESOURCE}, (RET, 1, 0))
    assert m.emu.reg_read(EAX) == SRV


def decals(m):
    """The deferred pass binds its three targets in the game's order, the albedo's texels as stored."""
    stage, table, backend = HEAP + 0x540000, HEAP + 0x550000, HEAP + 0x560000
    params, normal = HEAP + 0x570000, HEAP + 0x580000
    m.w(stage + 4, CONTEXT)
    m.w(CONTEXT + 0x119C, table)
    m.w(0x2260490, backend)
    for offset, target, view in ((0x6D8, normal, RTV + 16), (0x8B8, TARGET, RTV),
                                 (0x9F8, params, RTV + 32)):
        m.w(table + offset, target)
        m.w(target, 1)
        m.w(target + 0x14, view)
    m.w(TARGET + 0x10, STORED)
    m.run(0x178AEB, {0x178B39}, {EBP: stage})
    assert [m.r(backend + 0x298C + 4 * i) for i in range(4)] == [RTV + 16, STORED, RTV + 32, 0]


def forward(m):
    """The materials with draw_to_gbuffer have slot zero alone, the albedo's texels as stored."""
    view, models = HEAP + 0x540000, HEAP + 0x560000
    items, stage, table, backend = (HEAP + i * 0x10000 for i in range(0x57, 0x5B))
    m.w(stage + 4, CONTEXT)
    m.w(CONTEXT + 0x119C, table)
    m.w(CONTEXT + 0x4170, view)
    m.w(table + 0x8B8, TARGET)
    m.w(TARGET, 1)
    m.w(TARGET + 0x14, RTV)
    m.w(TARGET + 0x10, STORED)
    m.w(0x2260490, backend)
    for i in range(4):
        m.w(backend + 0x298C + 4 * i, 0x111)
    keep = (1, 1, 1, 0, 1, 0, 1)
    chosen = []
    for i, draw in enumerate(keep):
        item = items + i * 0x800
        surface, instance, record = item + 0x100, item + 0x200, item + 0x500
        m.w(models + i * 4, item)
        m.w(item + 0x38, surface)
        m.w(surface + 0x1C, instance)
        m.w(instance + 0x21C, record)
        m.w(instance + 0x220, 1)
        m.w(record + 0xA, draw)
        m.run(0x1B7310, {RET}, {EAX: item}, (RET,))
        assert (m.emu.reg_read(EAX) & 255) == 1 - draw
        if draw:
            chosen.append(item)
    end = models + len(keep) * 4
    m.run(0x1B9960, {RET}, {EAX: models}, (RET, end, 0))
    first = m.emu.reg_read(EAX)
    assert first == models + 12
    m.run(0x1B92C0, {RET}, stack=(RET, first + 4, end, first, 0))
    limit = m.emu.reg_read(EAX)
    assert limit == models + 4 * len(chosen)
    assert [m.r(i) for i in range(models, limit, 4)] == chosen
    m.w(view + 0x104C4, models)
    m.w(view + 0x104C8, limit)
    m.run(0x1771A0, {0x1772B7}, stack=(RET, stage))
    assert m.emu.reg_read(ESI) == items + 0x500
    assert [m.r(backend + 0x298C + 4 * i) for i in range(4)] == [STORED, 0, 0, 0]


def post(m):
    for operand in (0x1D6936, 0x1D6A09):
        assert m.text(m.r(operand)) == '$user$accum_ambient_lights'
    for va in (0x1B2E8D, 0x1B3476, 0x1B3494):
        m.run(va, {va + 5})
        assert m.emu.reg_read(ECX) == 32


def main():
    original = Path(sys.argv[1]).read_bytes()
    built, _ = base.build(original, "section", Path(base.default_bin("section")).read_bytes(),
                          None, Path(base.late_join_bin()).read_bytes())
    for test in (views, decals, forward, post):
        test(Machine(bytes(built)))
    for test in (weather.check_temporal, weather.check_motion):
        test(Machine(original), Machine(bytes(built)))
    print("427 OK. The albedo's two views, both decal paths, UNORM post scratch, both TAA and motion paths.")


if __name__ == '__main__':
    main()
