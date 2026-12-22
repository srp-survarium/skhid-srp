#!/usr/bin/env python3
"""Exercise the installed render-scale hooks, including process startup and fallback.

    python check_temporal_upscale_026g.py <original survarium.exe>
"""
from pathlib import Path
import struct
import sys

from unicorn.x86_const import (UC_X86_REG_EAX as EAX, UC_X86_REG_EBP as EBP, UC_X86_REG_EBX as EBX,
                               UC_X86_REG_ECX as ECX, UC_X86_REG_EDI as EDI, UC_X86_REG_EDX as EDX,
                               UC_X86_REG_ESP as ESP)

import patch_026g as base
import check_hud_options_026g as options
from check_rain_v021d_026g import (Machine, compile_stubs, run_compile, insert, set_project, CONTEXT,
                                   STUBS, OPTIONS, OPTIONS_SLOT, PROJECT, GAME_SCENE, RENDER_SCENE, HEAP, RET)
from check_v011w_render_026g import POST_STAGE as STAGE, EFFECT, post_stage, profile

WINDOW = HEAP + 0x480000
TABLE = WINDOW + 0x118
MANAGER = HEAP + 0x490000


class Startup(options.Run):
    def kernel(self, emu, address, size, name):
        if name == "VirtualProtect":
            self.word(self.read(emu.reg_read(ESP) + 16), 0x20)
        elif name != "FlushInstructionCache":
            return super().kernel(emu, address, size, name)
        emu.reg_write(EAX, 1)


def launch(built, percent):
    # The process's start takes the scale from user.cfg and installs the
    # hooks whatever it is: Apply changes it live.
    startup = Startup(built)
    kept, _ = startup.process_start(user_cfg=f"srp_render_scale {percent}\r\n".encode())
    assert kept
    m = Machine(built)
    for name, rva, vsize, *_ in base.Headers(built).sections(built):
        if name.rstrip(b"\0") == b".text" or name == base.ARENA_DATA_NAME:
            at = base.IMAGE_BASE + rva
            m.emu.mem_write(at, bytes(startup.emu.mem_read(at, vsize)))
    for site in [0x119B2B, 0x16322F, 0x163255, 0x1B346F]:
        assert m.emu.mem_read(site, 1) == b"\xe9", hex(site)
    return m


def compiles(stock, trial):
    # Every launch choice appends the scaled techniques: Apply can pick them.
    for m in (stock, trial):
        compile_stubs(m)
    for cache in [0, 1]:
        for start, pixel in [(0x1D6960, "temporal_upscale"), (0x1D61E0, "motion_blur_v011w")]:
            original = run_compile(stock, start, cache)
            for _ in range(2):
                result = run_compile(trial, start, cache)
                assert result == original, (hex(start), len(result))
                assert [e[4] for e in result[-1] if e[0] == "begin_pass"] == [pixel]
                if start == 0x1D6960:
                    expect = [(*e[:4], pixel, e[5]) if e[0] == "begin_pass" else e for e in original[0]]
                else:
                    expect = [(*e[:3], "$user$previous_present", e[4]) if e[:4] ==
                              ("set_texture", 0, "t_frame_color", "$user$accum_ambient_lights") else e for e in original[-2]]
                    assert expect != original[-2]
                assert result[-1] == expect
    for m in (stock, trial):
        m.stubs = {}


def windows(m):
    def api(slot, offset, pop, value):
        def result(_):
            m.emu.reg_write(EAX, value)
            return pop, None
        m.w(slot, STUBS + offset)
        m.stubs[STUBS + offset] = result

    api(0x870220, 0x30, 8, 0)            # CreateDirectoryA
    api(0x870238, 0x40, 8, 0xFFFFFFFF)   # FindFirstFileA
    api(0x870228, 0x50, 4, 0)            # FindClose


def draw(m, final):
    # No last-pass flags. The TAA input must still go directly to RT 32.
    post_stage(m, RENDER_SCENE)
    m.w(STAGE + 0xE4, EFFECT)
    m.w(STAGE + 0xD4, EFFECT)
    reg = m.emu.reg_read
    regs = {EBP: STAGE}
    m.run(0x1B2E3E, {0x1B2E43}, regs, frame=bytes(0x1B) + b"\1" + bytes(0x380))
    assert reg(ECX) == 32
    m.run(0x1B2E6C, {0x1B2EC2}, regs)
    m.run(0x1B2EC2, {0x1B2ECA}, regs)
    assert reg(EAX) == EFFECT and reg(ECX) == 3

    # A filmic map reads the full-size resolve from history for its blur.
    m.w(GAME_SCENE + 4, RENDER_SCENE)
    set_project(m, PROJECT, GAME_SCENE, {"srp_renderer_v011w": profile(200)})
    insert(m, PROJECT)
    m.run(0x1B2EC2, {0x1B2ECA}, regs)
    assert reg(EAX) == EFFECT and reg(ECX) == 3
    # The eight-place sequence and the saved history must switch with it.
    view, history = HEAP + 0x600000, HEAP + 0x630000
    m.w(CONTEXT + 0x119C, TABLE)
    m.w(CONTEXT + 0x4170, view)
    m.w(CONTEXT + 0x4E18 + 10 * 4, 0x3F800000)
    m.w(TABLE + 0x225C, history)
    m.w(history + 0x1AC, history + 0x400)
    for frame in range(1, 10):
        m.w(view + 0x1DE08, frame)
        pair = struct.pack("<4f", 0.25, -0.25, -0.25, 0.25)
        _, sp = m.run(0x1BE560, {0x1BE568}, {EBP: CONTEXT}, frame=bytes(0x18) + pair)
        offsets = m.emu.mem_read(sp + 0x18, len(pair))
        assert offsets[:8] == offsets[8:]
        _, sp = m.run(0x1B2F19, {0x1B2F1F}, regs)
        assert m.r(sp + 0x34) == ((frame & 7) | 0x20000 | (0x10000 if frame == 1 else 0))
        m.run(0x1B2F4A, {0x1B2F4F}, regs)
        assert reg(ECX) == 52
    m.run(0x1B2FB9, {0x1B2FE6}, regs)
    m.run(0x1B2FF0, {0x1B2FF8}, regs)
    assert reg(EAX) == EFFECT and reg(ECX) == 5
    m.run(0x1B306A, {0x1B306F}, regs)
    assert reg(ECX) == 52

    # Optional last pass. Its fill consumes one reference and the resolve
    # copies from the private full-size colour target into present.
    present, device, immediate, vtable = (HEAP + 0x430000 + i * 0x1000 for i in range(4))
    m.w(CONTEXT + 0x119C, TABLE)
    m.w(TABLE + 0x211C, present)
    m.w(present + 0x1AC, present + 0x400)
    m.w(0x2260478, device)
    m.w(device + 0x180, immediate)
    m.w(immediate, vtable)
    m.w(vtable + 0xBC, RET + 0x100)

    def fill(sp):
        assert m.r(sp + 4) == final and m.r(final) == 2
        m.w(final, 1)
        return 4, ("fill", final)

    def copy(sp):
        return 12, ("copy", m.r(sp + 4), m.r(sp + 8), m.r(sp + 12))

    m.stubs.update({0x1B10E0: fill, RET + 0x100: copy})
    for _ in range(2):
        m.events = []
        _, sp = m.run(0x1B346F, {0x1B34E3}, regs)
        assert reg(ESP) == sp and m.r(final) == 1
        assert m.events == [("fill", final), ("copy", immediate, present + 0x400, final + 0x800)]
    m.events = None


def sizes(m, percent):
    windows(m)
    m.w(OPTIONS_SLOT, OPTIONS)
    m.w(OPTIONS + 0xDC, 2)
    m.w(0x226047C, MANAGER)
    w, h = 1920, 1080
    m.w(WINDOW + 0x108, w)
    m.w(WINDOW + 0x10C, h)
    m.w(WINDOW + 0x114, 1)
    live, failed = {}, False
    attempts = []

    def make(sp):
        mgr, name, x, y, fmt, use, data, a, b, c = [m.r(sp + k) for k in range(4, 41, 4)]
        assert mgr == MANAGER and not (name or data or a or b or c)
        attempts.append((x, y, fmt, use))
        addr = HEAP + 0x500000 + len(attempts) * 0x1000
        if failed and use == 1:
            addr = 0
        else:
            live[addr] = attempts[-1]
            m.w(addr + 0x1C, addr + 0x400)
            m.w(addr + 0x400 + 0x1AC, addr + 0x800)
            m.w(addr + (0x14 if use else 0x18), addr + 0x900)
        m.emu.reg_write(EAX, addr)
        return 40, None

    def release(sp):
        addr = m.r(sp + 8)
        assert m.r(sp + 4) == MANAGER and not m.r(addr)
        del live[addr]
        return 8, None

    def resize(sp):
        assert [m.r(sp + i) for i in (4, 8, 12, 16)] == [WINDOW, h, 0, 1]
        assert m.emu.reg_read(EAX) == w
        return 16, ("remake",)

    m.stubs.update({0x3BF930: make, 0x3BFBC0: release, 0x119AB0: resize})

    def setup(aa, rebuild):
        m.w(OPTIONS + 0xF0, aa)
        m.events = []
        _, sp = m.run(0x13D273, {0x13D278}, {EBP: STAGE}, frame=bytes(0x2C) + struct.pack("<I", WINDOW))
        assert m.events == ([("remake",)] if rebuild else []), m.events
        if rebuild:
            expected = next(iter(live.values()))[:2] if live else (w, h)
            assert (m.r(sp + 0x34), m.r(sp + 0x30)) == expected
        m.events = None

    def create(width, reduced):
        side = lambda n: (n * percent + 100) // 200 * 2
        scene = (side(width), side(h)) if reduced else (width, h)
        _, sp = m.run(0x119B2B, {0x119B31}, {EBX: WINDOW}, stack=(0, width, h))
        assert (m.r(sp + 4), m.r(sp + 8)) == scene and m.r(sp) & 255
        assert list(live.values()) == ([(*scene, 44, 0), (width, h, 28, 1)] if reduced else []), live
        for site, index in [(0x16322F, 52), (0x163255, 54)]:
            for owner in [TABLE, TABLE + 0x4000]:
                _, sp = m.run(site, {site + 7}, {EDI: owner}, stack=scene)
                assert m.emu.reg_read(EDX) == index
                assert (m.r(sp), m.r(sp + 4)) == ((width, h) if owner == TABLE else scene)
        assert all(m.r(t) == 1 for t in live)

    setup(1, False)       # TAA off: the window's size, no targets to make
    create(w, False)
    setup(0, False)
    setup(2, True)
    create(w, True)
    setup(2, False)
    create(w - 1, True)   # two output widths can map to the same scene width
    create(w, True)
    draw(m, next(reversed(live)))
    setup(1, True)
    create(w, False)
    setup(1, False)
    setup(2, True)
    failed = True
    create(w, False)
    setup(2, False)       # no retry loop after a failed allocation
    failed = False
    create(w, True)
    setup(0, True)
    create(w, False)
    assert not live


def main():
    options.SLOTS["VirtualProtect"] = (0x870200, 4)
    options.KERNEL_DYNAMIC["FlushInstructionCache"] = 3
    original = Path(sys.argv[1]).read_bytes()
    built, _ = base.build(original, "section", Path(base.default_bin("section")).read_bytes(), None,
                          Path(base.late_join_bin()).read_bytes())
    built = bytes(built)
    stock = launch(built, 100)
    for percent in [85, 67]:
        trial = launch(built, percent)
        compiles(stock, trial)
        sizes(trial, percent)
        print(f"  ok {percent}% TAA, startup, both compilers, resize, resolve, motion, final pass and fallback")


if __name__ == "__main__":
    main()
