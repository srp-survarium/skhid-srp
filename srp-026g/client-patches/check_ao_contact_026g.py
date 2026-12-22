#!/usr/bin/env python3
"""Run patch 240, the ambient occlusion's contact program (rust/patches/src/ao_contact.rs,
vostok/ssao.rs; ../docs/notes/renderer-026g.md 5.6), in the default build beside the original exe.

    python check_ao_contact_026g.py <original survarium.exe>

Requires Python `unicorn`. Three steps of stage_ambient_occlusion::execute run in both exes over a
made-up stage, its effects with their passes and shaders, scene view, render options and stack;
every import a failure, GetCurrentThreadId 1:

- `ssao.decode_position` (0x17D92B, mov edi,[ebp+4] / mov eax,[ebp+18h]) to the stage's first pass
  (its apply_pass call, 0x17D93D) or past it (0x17D987, the depth downsample): the original always
  draws the pass (decode_position.ps into $user$frame_position_downsampled, render target 1); the
  build draws it, as the original does, only when a shader of a pass that can follow declares
  t_frame_position_downsampled (the game's own use_texture 0x3E31E0, run here on made-up hardware
  shaders): any technique of the SSAO effect (stage +14h), or the SSDO effect's (+1Ch) technique 0
  when SSDO will draw (options::use_ssdo: quality 3 with r_ssdo), whatever the map's ao_radius.
  With the players' programs (ssao-filter's ssdo.ps) no frame draws it; with the stock ssdo.ps a
  frame with SSDO does; a vertex or geometry shader counts as a pixel shader does; the effects
  are only read.
- `ssao.technique` (0x17DA44, mov [eax+5620h],ecx) to 0x17DA4A: the original stores the
  technique it chose (0 at r_ambient_occlusion_quality 1, 1 at 2 and 3); the build stores 2 or 3
  when the scene view's ao_radius (+28Ch) is 0 or more (the contact twins the compile adds), the
  original's below 0 (the per-map switch) and for a NaN.
- `ssao.parameters` (0x17DA8B, movss [esp+38h],xmm0) to 0x17DA91: ao_parameters as the pass sends
  it, the float4 at [esp+2Ch]; the build sends the radius's magnitude (a map switched off keeps
  0.26g's programs at its own radius), the rest the original's.

Everything else is the original's in both: the registers, the flags and the stack. The compile's
three sites (the begin_pass of each technique, the epilogue that adds the contact and
0.11e pairs) and the neutral clear are checked against the original. check_v011w_render_026g.py
runs that compiler and verifies the clear for marked and unmarked scenes.
For the optional horizon path, use the actual startup setting, execute the
three compilers and trace acquisition, binding and release of both targets.
"""
import struct
import sys

from unicorn import Uc, UC_ARCH_X86, UC_MODE_32, UC_HOOK_CODE, UC_PROT_ALL
from unicorn.x86_const import (UC_X86_REG_EAX, UC_X86_REG_EBP, UC_X86_REG_EBX, UC_X86_REG_ECX, UC_X86_REG_EDI,
                               UC_X86_REG_EDX, UC_X86_REG_EFLAGS, UC_X86_REG_EIP, UC_X86_REG_ESI, UC_X86_REG_ESP,
                               UC_X86_REG_XMM0)

import patch_026g as base

DECODE, DECODE_PASS, DOWNSAMPLE = 0x17D92B, 0x17D93D, 0x17D987
TECHNIQUE, TECHNIQUE_AFTER = 0x17DA44, 0x17DA4A
PARAMETERS, PARAMETERS_AFTER = 0x17DA8B, 0x17DA91
SITES = {0x17D860: "83c40c5056", DECODE: "8b7d048b4518", TECHNIQUE: "898820560000", PARAMETERS: "f30f11442438", 0x1CE638: "56660fd6400853",
         0x1CE7B6: "56660fd6400853", 0x1CE920: "5e5b8be55d"}
OPTIONS_SLOT = 0x2260498                                       # the render options' global
THREAD_SLOT = 0x870118
ENGINE_TSV = "engine_026g.tsv"
DATA, STACK, STUBS = 0x30000000, 0x21000000, 0x31000000
EFFECTS, EFFECTS_SIZE = 0x32000000, 0x20000                    # the SSAO and SSDO effects, made up
FORBIDDEN, THREAD = STUBS, STUBS + 0x10
EFFECT, VIEW = DATA, DATA + 0x8000
STAGE, CONTEXT, OPTIONS, DECODE_EFFECT = DATA + 0x9000, DATA + 0xA000, DATA + 0xF000, DATA + 0x6000
SP = STACK + 0x8000
# (what, the technique the pass chose, the scene view's ao_saturation and ao_radius)
PASSES = (
    ("quality 1, School (v0.69) (0.75, 2 m)", 0, 0.75, 2.0),
    ("quality 2/3, School (v0.69)", 1, 0.75, 2.0),
    ("quality 1, a native map (1.29, 1.25)", 0, 1.29, 1.25),
    ("quality 1, a radius of 0", 0, 1.0, 0.0),
    ("quality 1, a map switched off (-1.25)", 0, 1.0, -1.25),
    ("quality 2/3, a map switched off (-1.5)", 1, 1.2, -1.5),
    ("quality 1, a radius that is no number", 0, 1.0, float("nan")),
)
# (what, r_ambient_occlusion_quality, r_ssdo, the scene view's ao_radius)
DECODES = (
    ("quality 1, a native map (1.25)", 1, 0, 1.25),
    ("quality 2, a native map", 2, 0, 1.25),
    ("quality 3 without r_ssdo", 3, 0, 1.25),
    ("quality 2 with r_ssdo set (no SSDO below quality 3)", 2, 1, 1.25),
    ("quality 1, a radius of 0", 1, 0, 0.0),
    ("quality 1, a map switched off (-1.25: 0.26g's technique)", 1, 0, -1.25),
    ("quality 2, a map switched off (-1.5)", 2, 0, -1.5),
    ("quality 3 without r_ssdo, a map switched off", 3, 0, -1.5),
    ("quality 1, a radius that is no number", 1, 0, float("nan")),
    ("quality 3 with r_ssdo (the SSDO pass is drawn)", 3, 1, 1.25),
    ("quality 3 with r_ssdo, a map switched off", 3, 1, -1.5),
)
# The textures the stage's shaders declare (their DXBC's reflection): a pass is (vertex, geometry,
# pixel), None for no geometry shader. HALF is render target 1's name in a shader.
HALF = "t_frame_position_downsampled"
DEPTH = ("t_normal", "t_position", "t_random_rotates", "t_frame_depth_downsampled")
V011W = ("t_position", "t_normal", "t_random_rotates")
PASS = ((), None, DEPTH)                                       # no texture in the vertex shader, no geometry shader
# effect_ssao_accumulation's six techniques (0.26g's two, the contact pair, 0.11e's pair) and
# effect_ssdo's one, as the players' files compile them (ssao-filter's ssdo.ps reads the depth)
SSAO = (PASS, PASS, PASS, PASS, ((), None, V011W), ((), None, V011W))
SSDO = ((), None, ("t_normal", "t_random_rotates", "t_position"))
STOCK_SSDO = ((), None, ("t_normal", "t_random_rotates", HALF))
READS = ((), None, DEPTH + (HALF,))
NEVER, WITH_SSDO, ALWAYS = "in no frame", "with SSDO", "in every frame"
# (what, the SSAO effect's passes, the SSDO effect's pass, when the build draws the position pass)
PROGRAMS = (
    ("the players' programs", SSAO, SSDO, NEVER),
    ("the stock ssdo.ps", SSAO, STOCK_SSDO, WITH_SSDO),
    ("0.26g's quality 1 program declaring the texture", (READS,) + SSAO[1:], SSDO, ALWAYS),
    ("the last technique's program declaring it", SSAO[:5] + (READS,), SSDO, ALWAYS),
    ("the SSDO pass's vertex shader declaring it", SSAO, ((HALF,), None, SSDO[2]), WITH_SSDO),
    ("an SSAO pass's geometry shader declaring it", SSAO[:2] + (((), (HALF,), DEPTH),) + SSAO[3:], SSDO, ALWAYS),
)
KEPT = (UC_X86_REG_EAX, UC_X86_REG_EBX, UC_X86_REG_ECX, UC_X86_REG_EDX, UC_X86_REG_ESI, UC_X86_REG_EDI,
        UC_X86_REG_EBP)
FLAGS = 0x8D5                                                  # CF PF AF ZF SF OF


def bits(value):
    return struct.unpack("<I", struct.pack("<f", value))[0]


class Run:
    def __init__(self, data):
        self.emu = emu = Uc(UC_ARCH_X86, UC_MODE_32)
        for _, rva, vsize, raw, rsize, _ in base.Headers(data).sections(data):
            start = base.IMAGE_BASE + rva
            emu.mem_map(start, (max(vsize, rsize) + 0xFFF) & ~0xFFF, UC_PROT_ALL)
            emu.mem_write(start, bytes(data[raw:raw + min(rsize, vsize or rsize)]))
        for at, size in ((DATA, 0x10000), (STACK, 0x10000), (STUBS, 0x1000), (EFFECTS, EFFECTS_SIZE)):
            emu.mem_map(at, size, UC_PROT_ALL)
        emu.mem_write(THREAD, bytes.fromhex("b801000000c3"))     # GetCurrentThreadId: mov eax,1 / ret
        self.forbidden = []
        for line in open(ENGINE_TSV, encoding="utf-8"):
            cells = line.rstrip("\n").split("\t")
            if len(cells) > 4 and cells[4] == "import":
                self.word(int(cells[1], 16), FORBIDDEN)
        self.word(THREAD_SLOT, THREAD)
        emu.hook_add(UC_HOOK_CODE, self.stub, begin=FORBIDDEN, end=FORBIDDEN)

    def word(self, at, value):
        self.emu.mem_write(at, struct.pack("<I", value & 0xFFFFFFFF))

    def effects(self, ssao, ssdo):
        """The stage's SSAO and SSDO effects as their compiles leave them: a res_effect's techniques
        (+5624h..+5628h), a technique's passes (+8..+0Ch), a pass's vertex, geometry and pixel shader
        (+8, +0Ch, +10h), a shader's hardware shader (+4, 0 for none) and its texture records
        (+8F8h..+8FCh, 54h each: the name's pointer, the name at +0Ch)."""
        emu = self.emu
        emu.mem_write(EFFECTS, bytes(EFFECTS_SIZE))
        free = EFFECTS

        def room(size):
            nonlocal free
            at, free = free, free + ((size + 15) & ~15)
            assert free <= EFFECTS + EFFECTS_SIZE
            return at

        def shader(textures):
            at = room(0x1C)
            if textures is not None:
                hardware, records = room(0x900), room(0x54 * len(textures))
                for index, name in enumerate(textures):
                    self.word(records + 0x54 * index, records + 0x54 * index + 0xC)
                    emu.mem_write(records + 0x54 * index + 0xC, name.encode() + b"\0")
                self.word(hardware + 0x8F8, records)
                self.word(hardware + 0x8FC, records + 0x54 * len(textures))
                self.word(at + 4, hardware)
            return at

        def effect(passes):
            at, slots = room(0x5630), room(4 * len(passes))
            for index, shaders in enumerate(passes):
                technique, first, the_pass = room(0x10), room(4), room(0x18)
                self.word(slots + 4 * index, technique)
                self.word(technique + 8, first)
                self.word(technique + 0xC, first + 4)
                self.word(first, the_pass)
                for offset, textures in zip((8, 0xC, 0x10), shaders):
                    self.word(the_pass + offset, shader(textures))
            self.word(at + 0x5624, slots)
            self.word(at + 0x5628, slots + 4 * len(passes))
            return at

        return effect(ssao), effect((ssdo,))

    def stub(self, emu, address, size, _):
        self.forbidden.append(hex(struct.unpack("<I", bytes(emu.mem_read(emu.reg_read(UC_X86_REG_ESP), 4)))[0]))
        emu.emu_stop()

    def run(self, start, end, regs, xmm0=0, other_end=None):
        emu = self.emu
        for reg, value in regs.items():
            emu.reg_write(reg, value)
        emu.reg_write(UC_X86_REG_XMM0, xmm0)
        emu.reg_write(UC_X86_REG_ESP, SP)
        emu.reg_write(UC_X86_REG_EFLAGS, 0x202)
        stop = None
        if other_end is not None:
            stop = emu.hook_add(UC_HOOK_CODE, lambda emu, *_: emu.emu_stop(), begin=other_end, end=other_end)
        emu.emu_start(start, end, count=200_000)
        if stop is not None:
            emu.hook_del(stop)
        assert not self.forbidden, f"an import called: {self.forbidden}"
        assert emu.reg_read(UC_X86_REG_EIP) in (end, other_end), hex(emu.reg_read(UC_X86_REG_EIP))
        return {
            "end": emu.reg_read(UC_X86_REG_EIP),
            "registers": {reg: emu.reg_read(reg) for reg in KEPT},
            "flags": emu.reg_read(UC_X86_REG_EFLAGS) & FLAGS,
            "stack pointer": emu.reg_read(UC_X86_REG_ESP) - SP,
        }

    def decode(self, quality, ssdo, radius, ssao_passes, ssdo_pass, temporal=None):
        emu = self.emu
        self.word(OPTIONS_SLOT, OPTIONS)
        emu.mem_write(OPTIONS + 0xEC, struct.pack("<I", quality))
        emu.mem_write(OPTIONS + 0x106, bytes([ssdo]))
        emu.mem_write(STAGE + 4, struct.pack("<I", CONTEXT))
        emu.mem_write(STAGE + 0x18, struct.pack("<I", DECODE_EFFECT))
        ssao_effect, ssdo_effect = self.effects(ssao_passes, ssdo_pass)
        self.word(STAGE + 0x14, ssao_effect)
        self.word(STAGE + 0x1C, ssdo_effect)
        made = bytes(emu.mem_read(EFFECTS, EFFECTS_SIZE))
        emu.mem_write(CONTEXT + 0x4170, struct.pack("<I", VIEW))
        emu.mem_write(VIEW + 0x288, struct.pack("<2f", 1.0, radius))
        emu.mem_write(DECODE_EFFECT + 0x5620, struct.pack("<I", 0x77777777))
        emu.mem_write(SP, bytes(range(0x40)))
        regs = {UC_X86_REG_EAX: OPTIONS, UC_X86_REG_EBX: 0x11111101, UC_X86_REG_ECX: 0x55555555,
                UC_X86_REG_EDX: 0x22222222, UC_X86_REG_ESI: 0, UC_X86_REG_EDI: 0x66666666,
                UC_X86_REG_EBP: STAGE}
        if temporal is not None:
            self.word(SP + 0x14, bits(float(temporal)))
        out = self.run(DECODE, DECODE_PASS, regs, other_end=DOWNSAMPLE)
        out["effects"] = bytes(emu.mem_read(EFFECTS, EFFECTS_SIZE)) == made
        out["technique"] = struct.unpack("<I", bytes(emu.mem_read(DECODE_EFFECT + 0x5620, 4)))[0]
        out["frame"] = bytes(emu.mem_read(SP, 0x40))
        return out

    def technique(self, chosen, saturation, radius):
        emu = self.emu
        emu.mem_write(EFFECT + 0x5620, struct.pack("<I", 0x77777777))
        emu.mem_write(VIEW + 0x288, struct.pack("<2f", saturation, radius))
        emu.mem_write(SP, bytes(range(0x40)))
        regs = {UC_X86_REG_EAX: EFFECT, UC_X86_REG_EBX: 0x11111111, UC_X86_REG_ECX: chosen,
                UC_X86_REG_EDX: 0x22222222, UC_X86_REG_ESI: 0x33333333, UC_X86_REG_EDI: VIEW,
                UC_X86_REG_EBP: STAGE}
        out = self.run(TECHNIQUE, TECHNIQUE_AFTER, regs)
        out["technique"] = struct.unpack("<I", bytes(emu.mem_read(EFFECT + 0x5620, 4)))[0]
        out["registers"].pop(UC_X86_REG_ECX)
        out["frame"] = bytes(emu.mem_read(SP, 0x40))
        return out

    def parameters(self, saturation, radius):
        emu = self.emu
        frame = bytearray(range(0x40))
        frame[0x2C:0x34] = struct.pack("<2f", saturation, radius)
        emu.mem_write(SP, bytes(frame))
        regs = {UC_X86_REG_EAX: 0x55555555, UC_X86_REG_EBX: 0x11111111, UC_X86_REG_ECX: SP + 0x2C,
                UC_X86_REG_EDX: 0x22222222, UC_X86_REG_ESI: 0x33333333, UC_X86_REG_EDI: 0x66666666,
                UC_X86_REG_EBP: 0x44444444}
        out = self.run(PARAMETERS, PARAMETERS_AFTER, regs)
        out["frame"] = bytes(emu.mem_read(SP, 0x40))
        return out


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


def check_horizon(original, built):
    import check_hud_options_026g as options
    import check_rain_v021d_026g as rig
    import check_v011w_render_026g as weather

    start, size = next((base.IMAGE_BASE + rva, vsize)
                       for name, rva, vsize, *_ in base.Headers(built).sections(built)
                       if name == base.ARENA_DATA_NAME)
    stock = rig.Machine(original)
    rig.compile_stubs(stock)
    for enabled in (False, True):
        startup = options.Run(built)
        kept, _ = startup.process_start(user_cfg=b"srp_horizon_ao on\r\n" if enabled else None)
        assert kept
        game = rig.Machine(built)
        run = Run(built)
        emu = run.emu
        arena = bytes(startup.emu.mem_read(start, size))
        game.emu.mem_write(start, arena)
        emu.mem_write(start, arena)
        rig.compile_stubs(game)
        for caching in (1, 0):
            for entry, name in ((0x1CE5D0, "horizon_ao"), (0x17E080, "horizon_filter"), (0x17EBF0, "horizon_filter_bent")):
                native = rig.run_compile(stock, entry, caching)
                for _ in range(2):
                    techniques = rig.run_compile(game, entry, caching)
                    assert techniques[:len(native)] == native
                    if entry == 0x1CE5D0:
                        assert len(techniques) == 10
                        movers = "baked_ao_movers"
                        additions = zip(native * 2, techniques[6:], (name, name + "_bent", movers, movers + "_bent"))
                    else:
                        assert len(techniques) == 6
                        additions = zip(native[2:3] * 2, techniques[4:], (name, name.replace("horizon_filter", "baked_ao_resolve")))
                    for ref, extra, ps in additions:
                        want = [(*e[:4], ps, *e[5:]) if e[0] == "begin_pass" else e for e in ref]
                        if ps.startswith("baked_ao_resolve"):   # it reads the normal too
                            plain = next(e for e in ref if e[2:3] == ("t_position",))
                            last = max(i for i, e in enumerate(want) if e[0] == "set_texture")
                            want.insert(last + 1, (*plain[:2], "t_normal", "$user$normal", *plain[4:]))
                        assert extra == want, (caching, hex(entry), extra, want)

        def read(at):
            return struct.unpack("<I", bytes(emu.mem_read(at, 4)))[0]

        table, rt0, rt1, backend = DATA + 0x1000, DATA + 0x4000, DATA + 0x4100, DATA + 0x5000
        run.word(CONTEXT + 0x119C, table)
        run.word(0x2260490, backend)
        for index, target in ((20, rt0), (28, rt1)):
            run.word(table + 0x98 + index * 0xA0, target)
            run.word(target, 3)
            run.word(target + 0x14, 100 + index)
            run.word(target + 0x20, 640)
            run.word(target + 0x24, 360)
        # project.insert after a real process_start can open the run
        # logs. Model an existing directory and an empty enumeration.
        # The project fixture already makes CreateFileA fail.
        def windows(slot, offset, pop, value):
            def result(_):
                game.emu.reg_write(UC_X86_REG_EAX, value)
                return pop, None
            game.w(slot, rig.STUBS + offset)
            game.stubs[rig.STUBS + offset] = result

        game.stubs = {}
        windows(0x870220, 0x30, 8, 0)            # CreateDirectoryA
        windows(0x870238, 0x40, 8, 0xFFFFFFFF)   # FindFirstFileA
        windows(0x870228, 0x50, 4, 0)            # FindClose
        game.w(weather.GAME_SCENE + 4, weather.RENDER_SCENE)
        rig.set_project(game, weather.PROJECT, weather.GAME_SCENE, {"srp_renderer_v011w": weather.profile(300)})
        rig.insert(game, weather.PROJECT)
        # Reuse the project table, and switch between this scene and the lobby.
        emu.mem_write(start, bytes(game.emu.mem_read(start, size)))
        ui = options.Run(built)
        ui.windows_world()
        ui.start()
        apply = chooser(ui, run, (start, size), "srp_horizon_ao")
        stale = False
        for quality, ssdo, radius, filtering, alpha in (
                (3, 1, 1.5, 1, False), (1, 1, 1.5, 1, False), (2, 1, 1.5, 1, False),
                (3, 1, 1.5, 1, True), (3, 0, 1.5, 1, False), (3, 1, 1.5, 0, False),
                (3, 1, -1.5, 1, False), (3, 1, float("nan"), 1, False), (3, 1, 1.5, 1, False)):
            run.word(CONTEXT + 0x416C, weather.RENDER_SCENE if alpha else weather.LOBBY_SCENE)
            emu.mem_write(OPTIONS + 0x12E, bytes([filtering]))
            temporal = quality == 3
            out = run.decode(quality, ssdo, radius, SSAO, STOCK_SSDO, temporal)
            active = enabled and quality >= 2 and filtering and radius >= 0 and not alpha
            use_ssdo = ssdo and quality == 3
            bent = use_ssdo and active
            assert out["end"] == (DECODE_PASS if use_ssdo and not bent else DOWNSAMPLE)
            prime = stale and temporal and not active
            stale = active or (stale and not temporal)
            assert read(SP + 0x14) == bits(float(temporal and not active and not prime))
            if use_ssdo:
                out = run.run(0x17D9D5, 0x17D9DA, {UC_X86_REG_EBP: STAGE, UC_X86_REG_EBX: 1}, other_end=0x17DA15)
                assert out["end"] == (0x17DA15 if bent else 0x17D9DA)
                assert out["registers"][UC_X86_REG_EBX] == 1 and out["stack pointer"] == 0
            chosen = int(quality >= 2)
            want = 6 + int(bent) if active else chosen + (4 if alpha else 2 if radius >= 0 else 0)
            assert run.technique(chosen, 1.0, radius)["technique"] == want, (enabled, quality, want, alpha)
            # Original get_rt calls and fill_surface up to the view writes,
            # then resume after DrawIndexed to exercise both releases.
            run.word(SP + 4, 0)
            run.word(SP + 8, CONTEXT)
            out = run.run(0x17DAAB, 0x17D2E1, {UC_X86_REG_EBP: STAGE, UC_X86_REG_ESI: 0})
            assert out["stack pointer"] == -0x1C
            assert (read(rt0), read(rt1)) == (4, 3 + int(bent))
            assert (read(backend + 0x298C), read(backend + 0x2990)) == (120, 128 if bent else 0)
            emu.emu_start(0x17D4E4, 0x17DAC1, count=100)
            assert emu.reg_read(UC_X86_REG_EIP) == 0x17DAC1 and emu.reg_read(UC_X86_REG_ESP) == SP + 12
            assert (read(rt0), read(rt1)) == (3, 3)
            out = run.run(0x17DBBD, 0x17DBC2, {UC_X86_REG_EAX: EFFECT})
            assert out["registers"][UC_X86_REG_ECX] == (4 if active else 2)
        # No new compile. Apply between the scalar/bent decision and the
        # spatial filter. A spatial-only frame must retain the invalidation.
        apply("1")
        for quality in (2, 3):
            run.decode(quality, 1, 1.5, SSAO, STOCK_SSDO, True)
            assert read(SP + 0x14) == 0
            apply("0")
            spatial = run.run(0x17DBBD, 0x17DBC2, {UC_X86_REG_EAX: EFFECT})
            assert spatial["registers"][UC_X86_REG_ECX] == 4
            for temporal, use_history, write_history in (
                    (False, False, False), (True, False, True), (True, True, True)):
                run.decode(quality, 1, 1.5, SSAO, STOCK_SSDO, temporal)
                assert read(SP + 0x14) == bits(float(use_history))
                draw = run.run(0x17DB2D, 0x17DB44, {UC_X86_REG_EBP: STAGE, UC_X86_REG_EBX: 0},
                               other_end=0x17DBC2)
                assert draw["end"] == (0x17DB44 if use_history else 0x17DBC2)
                if not use_history:
                    assert draw["registers"][UC_X86_REG_ECX] == 2
                save = run.run(0x17DDBB, 0x17DDD2, {}, other_end=0x17E011)
                assert save["end"] == (0x17DDD2 if write_history else 0x17E011)
            apply("1")
    print("  ok live horizon AO, scalar and bent compiles, filter changes, fresh history and both target lifetimes")


def main():
    original = open(sys.argv[1], "rb").read()
    code = open(base.default_bin("section"), "rb").read()
    built, _ = base.build(original, "section", code, None, open(base.late_join_bin(), "rb").read())
    failed = 0

    def case(what, ok, detail=""):
        nonlocal failed
        failed += not ok
        print(f"  {'ok' if ok else 'FAIL'}  {what}" + (f"\n      {detail}" if not ok and detail else ""))

    def at(data, va, n):
        return bytes(data[va - 0x11000 + 0x400:][:n])

    for site, code_hex in SITES.items():
        want = bytes.fromhex(code_hex)
        case(f"{site:#x}: the original's code is the table's", at(original, site, len(want)) == want,
             at(original, site, len(want)).hex())
        case(f"{site:#x}: hooked in the build", at(built, site, 1) == b"\xe9", at(built, site, 1).hex())
    stock_run, build_run = Run(original), Run(bytes(built))
    frames = [(f"{programs}, {what}", quality, ssdo, radius, ssao_passes, ssdo_pass,
               when == ALWAYS or (when == WITH_SSDO and quality == 3 and ssdo == 1))
              for programs, ssao_passes, ssdo_pass, when in PROGRAMS for what, quality, ssdo, radius in DECODES]
    for what, quality, ssdo, radius, ssao_passes, ssdo_pass, drawn in frames:
        was = stock_run.decode(quality, ssdo, radius, ssao_passes, ssdo_pass)
        now = build_run.decode(quality, ssdo, radius, ssao_passes, ssdo_pass)
        case(f"{what}: the original draws the position pass", was["end"] == DECODE_PASS and was["technique"] == 0,
             f"{was['end']:#x}, technique {was['technique']:#x}")
        case(f"{what}: the build only reads the effects", now["effects"])
        if drawn:
            case(f"{what}: the build draws it", now["end"] == DECODE_PASS, f"{now['end']:#x}")
            keys = ("registers", "flags", "stack pointer", "frame", "technique")
        else:
            case(f"{what}: the build goes on to the depth downsample", now["end"] == DOWNSAMPLE, f"{now['end']:#x}")
            case(f"{what}: the pass's effect untouched", now["technique"] == 0x77777777, f"{now['technique']:#x}")
            # What the downsample takes from before the pass: the stage (EBP), ESI 0 and the stack
            # (EAX and EDI are the pass's own, the flags its add's; the downsample reads none).
            for reg in (UC_X86_REG_EAX, UC_X86_REG_EDI):
                was["registers"].pop(reg), now["registers"].pop(reg)
            keys = ("registers", "stack pointer", "frame")
        for key in keys:
            case(f"{what}: the position pass's {key} as the original's", was[key] == now[key],
                 f"{was[key]!r} / {now[key]!r}")
    for what, chosen, saturation, radius in PASSES:
        was, now = stock_run.technique(chosen, saturation, radius), build_run.technique(chosen, saturation, radius)
        case(f"{what}: the original applies technique {chosen}", was["technique"] == chosen, was["technique"])
        want = chosen + 2 if radius >= 0 else chosen
        case(f"{what}: the build applies {want}", now["technique"] == want, now["technique"])
        for key in ("registers", "flags", "stack pointer", "frame"):
            case(f"{what}: the {key} as the original's", was[key] == now[key], f"{was[key]!r} / {now[key]!r}")
        was, now = stock_run.parameters(saturation, radius), build_run.parameters(saturation, radius)
        sent = struct.unpack("<2f", now["frame"][0x2C:0x34])
        want_radius = abs(radius) if radius == radius else radius
        case(f"{what}: the build sends ({saturation}, {want_radius})",
             sent[0] == struct.unpack("<f", struct.pack("<f", saturation))[0]
             and (bits(sent[1]) == bits(want_radius) if radius == radius else sent[1] != sent[1]), sent)
        frame_was, frame_now = bytearray(was["frame"]), bytearray(now["frame"])
        frame_was[0x30:0x34] = frame_now[0x30:0x34] = b"\0\0\0\0"
        case(f"{what}: the rest of the frame as the original's", frame_was == frame_now)
        for key in ("registers", "flags", "stack pointer"):
            case(f"{what}: ao_parameters' {key} as the original's", was[key] == now[key],
                 f"{was[key]!r} / {now[key]!r}")
    check_horizon(original, bytes(built))
    if failed:
        raise SystemExit(f"patch 240: {failed} failed")
    print(f"patch 240: {len(PASSES)} passes: the contact twin (technique 2, 3) on a map whose ao_radius is 0 or more, "
          f"0.26g's below 0 with the radius's magnitude sent; registers, flags and stack the original's; the "
          f"compile's three sites hooked; {len(frames)} frames ({len(PROGRAMS)} sets of programs at {len(DECODES)} "
          f"settings): the half-resolution position pass drawn only when a shader of an SSAO technique, or of "
          f"the SSDO pass in a frame with SSDO, declares its texture")


if __name__ == "__main__":
    main()
