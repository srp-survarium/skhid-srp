#!/usr/bin/env python3
"""Run both decal-UV hooks in the linked client and inspect each draw's material-channel flags."""
from pathlib import Path
import sys

from unicorn import UC_HOOK_CODE
from unicorn.x86_const import (UC_X86_REG_EAX, UC_X86_REG_ECX, UC_X86_REG_EDI, UC_X86_REG_EDX,
                               UC_X86_REG_EFLAGS, UC_X86_REG_ESI, UC_X86_REG_ESP)

import check_forward_effects_026g as fx
import patch_026g as base


class DrawRun(fx.Run):
    real_constant = False

    def probe_stub(self, emu, address, name, taken):
        if self.real_constant and name == "set_ps_constant":
            return  # execute the game's stamp, slot, buffer selection and counter
        return super().probe_stub(emu, address, name, taken)


def check_programs(stock, run, surface, draw):
    table, slots = fx.BACKEND + 0x3000, fx.BACKEND + 0x3400
    buffers = [slots + 0x100, slots + 0x200]
    run.word(fx.BACKEND + 0x16e4, table)
    run.word(table + 0x310, slots)
    for slot, buffer in enumerate(buffers):
        run.word(slots + slot*4, buffer)
    run.word(fx.HOST + 0x10, 32)
    count = fx.BACKEND + 0x29c0
    run.word(count, 0xfffffffe)
    changes, saves = [], []

    def store(emu, addr, size, data):
        sp = emu.reg_read(UC_X86_REG_ESP)
        dst = run.read(sp + 4)
        width = emu.reg_read(UC_X86_REG_ESI)
        assert dst in buffers and emu.reg_read(UC_X86_REG_ECX) == 32 and width == 16
        changes.append(dst)
        emu.mem_write(dst + 32, bytes(emu.mem_read(emu.reg_read(UC_X86_REG_EAX), width)))
        run.ret(sp, 4)

    run.real_constant = True
    copy = run.emu.hook_add(UC_HOOK_CODE, store, begin=0x11b5a0, end=0x11b5a0)
    # The lock asks for the thread id. An unbound world draw never needs it.
    thread = run.read(fx.THREAD_SLOT)
    watch = run.emu.hook_add(UC_HOOK_CODE, lambda *_: saves.append(1), begin=thread, end=thread)
    model = surface + 0x300
    run.word(surface + 0x3c, model)
    expected = [(0.,)*4, (0.,)*4]
    # Two programs, same mask on successive draws, including clearing a
    # previously baked channel in the second program. Then each unbound case.
    for i, (program, mask, mode) in enumerate([
            (0, 1, 'bound'), (0, 0, 'bound'), (1, 15, 'bound'), (0, 0, 'bound'), (1, 0, 'bound'),
            (0, 15, 'stale'), (1, 1, 'missing'), (1, 1, 'surface'), (0, 1, 'model')]):
        changes.clear()
        saves.clear()
        run.word(fx.BACKEND + 0x2a3c, 21 + i)
        run.word(fx.HOST + 0x28, 21 + i if mode in ('bound', 'missing') else 20 + i)
        run.word(fx.HOST + 0x14, (16 << 16) | (0xffff if mode == 'missing' else program))
        run.emu.mem_write(surface + 0x63, bytes([mode == 'surface']))
        run.emu.mem_write(model + 0x114, bytes([mode == 'model']))
        for channel in range(4):
            run.word(surface + channel*4, surface + 0x100 if mask & (1 << channel) else 0)
        regs = {**draw, UC_X86_REG_EFLAGS: 0x8d7 if i%2 else 2}
        assert run.span(0x1777E6, 0x1777ED, regs) == stock.span(0x1777E6, 0x1777ED, regs)
        assert run.emu.reg_read(UC_X86_REG_EFLAGS) == stock.emu.reg_read(UC_X86_REG_EFLAGS)
        assert run.read(count) == (0xffffffff + i) & 0xffffffff
        assert bool(saves) == (mode not in ('stale', 'missing'))
        if mode == 'bound':
            expected[program] = tuple(float(bool(mask & (1 << j))) for j in range(4))
        assert changes == ([buffers[program]] if mode == 'bound' else [])
        assert [run.floats(buf + 32, 4) for buf in buffers] == expected
    run.word(surface + 0x3c, 0)
    run.word(surface, 0)
    run.word(fx.HOST + 0x28, run.read(fx.BACKEND + 0x2a3c))
    run.real_constant = False
    run.emu.hook_del(copy)
    run.emu.hook_del(watch)
    print("two program buffers, stamps, slots, wrapping counter, both foreground bytes and flags matched")


def check(original, built):
    stage, surface, thread = 0x38000000, 0x38001000, 0x38002000
    stock, patched = fx.Run(original, 0), DrawRun(built, 0)
    patched.emu.mem_map(fx.BACKEND, 0x4000)
    patched.emu.mem_map(fx.HOST, 0x1000)
    for run in (stock, patched):
        run.emu.mem_map(stage, 0x3000)
        run.word(fx.BACKEND_GLOBAL, fx.BACKEND)
        run.emu.mem_write(thread, bytes.fromhex('b801000000c3'))
        run.word(fx.THREAD_SLOT, thread)
    ctor = {UC_X86_REG_ESI: stage}
    draw = {UC_X86_REG_EDI: fx.BACKEND, UC_X86_REG_EDX: surface}
    name = 'srp_weapon_bake_channels'
    assert patched.span(0x1777E6, 0x1777ED, draw) == stock.span(0x1777E6, 0x1777ED, draw)
    assert not patched.probe_calls
    assert patched.span(0x177000, 0x177005, ctor) == stock.span(0x177000, 0x177005, ctor)
    assert [call for _, call in patched.probe_calls] == [
        ('create', name), ('assign', name), ('register', fx.BACKEND, name, 0)]
    # Complete a bake, then draw a plain surface again on the same backend.
    for mask in (*range(16), 0):
        values = tuple(float(bool(mask & (1 << i))) for i in range(4))
        for run in (stock, patched):
            for i, bound in enumerate(values):
                run.word(surface + 4*i, surface + 0x100 if bound else 0)
        assert patched.span(0x1777E6, 0x1777ED, draw) == stock.span(0x1777E6, 0x1777ED, draw)
        assert [call for _, call in patched.probe_calls] == [('set_ps_constant', fx.HOST, fx.BACKEND, values)]
    print("registered the shader host and selected all 16 combinations of native texture slots on successive draws")

    check_programs(stock, patched, surface, draw)

    # Feed the actual local HUD hook and sample the renderer that shares
    # its clock. A later draw must never inherit an earlier surface's tile.
    ui, world, game, client, player, event = [stage + i for i in (0x3000, 0x4000, 0x5000, 0xb000, 0xc000, 0xd000)]
    patched.emu.mem_map(ui, 0xc000)
    sp = fx.scroll.STACK + 0x70000
    patched.word(sp + 4, ui)
    patched.word(ui + 0x18, world)
    patched.word(world + 0x9c, game)
    patched.word(game + 0x53ac, client)
    patched.word(client + 4, player)
    patched.word(player + 0x114, 3)
    tick = thread + 0x100
    patched.emu.mem_write(tick, b'\xa1' + (tick + 16).to_bytes(4, 'little') + b'\xc3')
    patched.word(0x870090, tick)

    patched.word(player + 0x328, 100)
    patched.word(player + 0x33c, 0xff)

    def line(ms, victim, killer, cause=1, *, repeat=False, life=77):
        patched.word(tick + 16, ms)
        patched.word(event, victim | (killer << 8))
        patched.word(event + 4, cause)
        patched.word(event + 8, life)
        patched.word(event + 0x24, ms)
        patched.word(sp + 8, victim)
        patched.word(sp + 12, killer)
        patched.word(sp + 20, cause)
        patched.span(0x237C70, 0x238224 if repeat else 0x237C76, {UC_X86_REG_EDI: event})

    def pose(ms, x=0., y=0., foreground=True, baked=False):
        patched.word(tick + 16, ms)
        patched.emu.mem_write(surface + 0x63, bytes([int(foreground)]))
        patched.word(surface, surface + 0x100 if baked else 0)
        patched.span(0x1777E6, 0x1777ED, draw)
        values = (1. if baked else x, y, 0., 0.)
        assert [call for _, call in patched.probe_calls] == [('set_ps_constant', fx.HOST, fx.BACKEND, values)]

    line(100, 4, 2)
    line(110, 3, 3)
    line(120, 1, 0xff)
    line(200, 5, 3)
    line(220, 5, 3, repeat=True)
    line(240, 2, 3, 0x0100)  # extra icon alone
    line(260, 6, 3)
    pose(460)
    line(500, 3, 0xff, 3, life=100)  # local death without a killer
    patched.word(player + 0x33c, 0)
    line(600, 7, 3)
    patched.word(player + 0x33c, 0xff)
    patched.word(player + 0x328, 710)
    line(700, 8, 3)  # sealed after respawn, from before it
    line(750, 9, 3)
    line(780, 10, 3, 0)
    line(800, 11, 3)
    line(820, 11, 3, repeat=True)
    pose(990)
    line(1000, 12, 3, 0x0201)  # third, even with an extra icon
    pose(1200, .75, .75)
    pose(1200, foreground=False)
    pose(1200, baked=True)
    line(1300, 12, 3, repeat=True)
    line(1350, 13, 3)
    pose(1600, .25, .25)
    pose(3100)
    line(3150, 14, 3)
    pose(3350)
    line(3400, 15, 3)  # sixth
    pose(3600, .75, .75)
    line(3650, 3, 2, life=710)
    pose(3700)
    print("crabs danced on headshots 3 and 6 only, kept bakes, ignored stale and repeated lines, reset on death")


if __name__ == '__main__':
    source = Path(sys.argv[1]).read_bytes()
    client, _ = base.build(source, "section", Path(base.default_bin("section")).read_bytes(), None,
                           Path(base.late_join_bin()).read_bytes())
    check(source, client)
