#!/usr/bin/env python3
"""Exercise both compiler paths and change tone during a live frame in the patched image."""
from pathlib import Path
import sys

from unicorn.x86_const import UC_X86_REG_EAX, UC_X86_REG_EBP, UC_X86_REG_EBX, UC_X86_REG_ESP

import patch_026g as base
import check_hud_options_026g as options
import check_v011w_render_026g as weather
from check_rain_v021d_026g import Machine, VIEW, STUBS, compile_stubs, run_compile


def launch(built, config):
    run = options.Run(built)
    kept, _ = run.process_start(user_cfg=config)
    assert kept
    m = Machine(built)
    for name, rva, vsize, *_ in base.Headers(built).sections(built):
        if name == base.ARENA_DATA_NAME:
            at = base.IMAGE_BASE + rva
            m.emu.mem_write(at, bytes(run.emu.mem_read(at, vsize)))
            # Transferring startup state enables dated logs on project insert.
            # No real directory or old logs in the test. CreateFileA already
            # returns INVALID_HANDLE_VALUE in Machine.
            for i, (api, result) in enumerate([("CreateDirectoryA", 1), ("FindFirstFileA", -1),
                                                ("GetModuleHandleA", 0)]):
                slot, args = options.SLOTS[api]
                stub = STUBS + 0x40 + 16 * i
                m.emu.mem_write(stub, b"\xb8" + result.to_bytes(4, "little", signed=True) + bytes([0xC2, 4 * args, 0]))
                m.w(slot, stub)
            run.start()
            return m, chooser(run, m, (at, vsize), "srp_tone_mapping")
    raise AssertionError("missing arena data")


def chooser(ui, render, span, name):
    """Run real Settings callbacks on the UI machine. Transfer only writes
    to shared arena data, keeping any in-flight renderer state intact."""
    start, size = span

    def apply(value):
        before = ui.emu.mem_read(start, size)
        answer, saves = ui.callback(name, value)
        assert saves == 1 and answer[0][2][2:4] == (value, value), (saves, answer)
        after = ui.emu.mem_read(start, size)
        for i, (a, b) in enumerate(zip(before, after)):
            if a != b:
                render.emu.mem_write(start + i, bytes([b]))

    return apply


def compiles(stock, trial):
    weather.check_post_compiles(stock, trial)
    for m in (stock, trial):
        compile_stubs(m)
    for caching in [0, 1]:
        native = run_compile(stock, 0x1D4C90, caching)
        assert [e[4] for t in native for e in t if e[0] == "begin_pass"] == [
            "gather_log_luminance", "gather_luminance", "gather_exp_luminance"]
        histogram = [(*e[:4], "filmic_histogram", e[5]) if e[0] == "begin_pass" else e for e in native[1]]
        for _ in range(2):
            assert run_compile(trial, 0x1D4C90, caching) == native + [histogram]
    for m in (stock, trial):
        m.stubs = {}


def draw(m, initial, apply):
    stage, effect = weather.POST_STAGE, weather.EFFECT
    scene, lobby = weather.RENDER_SCENE, weather.LOBBY_SCENE
    weather.post_stage(m, scene)
    m.w(stage + 0x78, effect)
    m.w(VIEW + 0x1DE08, 12)

    def reduce(target, tone):
        m.w(effect + 0x5620, 0xAA)
        _, sp = m.run(0x1B127A, {0x1B1298}, regs={UC_X86_REG_EBP: stage, UC_X86_REG_EBX: target})
        reg = m.emu.reg_read
        assert reg(UC_X86_REG_ESP) == sp and reg(UC_X86_REG_EAX) == effect
        assert reg(UC_X86_REG_EBX) == target and reg(UC_X86_REG_EBP) == stage
        expected = 2 if target == 62 else (3 if tone else 1)
        assert m.r(effect + 0x5620) == expected, (target, tone, expected, m.r(effect + 0x5620))

    def frame(tone, drawn, marked, index, quality, mid=None):
        for target in range(69, 61, -1):
            reduce(target, tone)
            if mid and target == 67:
                mid()
        actual = weather.blend_apply(m, drawn, index, quality)
        # A 0.11 weather draws with its own curve under either choice.
        assert actual == (1 if marked else 2 * tone), (tone, marked, index, actual)
        m.w(VIEW + 0x1DE08, m.r(VIEW + 0x1DE08) + 1)

    frame(initial, scene, False, 0, 3)
    m.w(weather.GAME_SCENE + 4, scene)
    weather.set_project(m, weather.PROJECT, weather.GAME_SCENE, {"srp_renderer_v011w": weather.profile(200)})
    weather.insert(m, weather.PROJECT)
    alt = 1 - initial
    for index in weather.BLENDS:
        for quality in range(4):
            frame(initial, scene, True, index, quality, lambda: apply(str(alt)))
            frame(alt, scene, True, index, quality)
            frame(alt, lobby, False, index, quality, lambda: apply(str(initial)))
            frame(initial, lobby, False, index, quality)
    weather.remove(m, weather.PROJECT)
    # A missing blend must not carry a pending choice to the next view or frame.
    reduce(69, initial)
    apply(str(alt))
    m.w(VIEW + 0x1DE08, m.r(VIEW + 0x1DE08) + 1)
    frame(alt, scene, False, 2, 1)
    reduce(69, alt)
    apply(str(initial))
    m.w(weather.CONTEXT + 0x4170, VIEW + 0x80000)
    reduce(68, initial)
    assert weather.blend_apply(m, scene, 0) == 2 * initial


def main():
    original = Path(sys.argv[1]).read_bytes()
    built, _ = base.build(original, "section", Path(base.default_bin("section")).read_bytes(), None,
                          Path(base.late_join_bin()).read_bytes())
    built = bytes(built)
    weather.check_post(Machine(original), Machine(built))
    for config in [b"", b"srp_tone_mapping classic\r\n", b"srp_tone_mapping unknown\r\n",
                   b"srp_tone_mapping filmic\r\n"]:
        trial, apply = launch(built, config)
        compiles(Machine(original), trial)
        draw(trial, int(b"filmic" in config), apply)
    print("  ok startup, live tone choice, weather and all post variants on both compiler paths")


if __name__ == "__main__":
    main()
