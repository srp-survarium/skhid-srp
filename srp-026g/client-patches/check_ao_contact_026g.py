#!/usr/bin/env python3
"""Run patch 240, the ambient occlusion's contact program (rust/patches/src/ao_contact.rs,
vostok/ssao.rs; ../docs/notes/renderer-026g.md 5.6), in the default build beside the original exe.

    python check_ao_contact_026g.py <original survarium.exe>

Requires Python `unicorn`. Three steps of stage_ambient_occlusion::execute run in both exes over a
made-up stage, effect, scene view, render options and stack; every import a failure,
GetCurrentThreadId 1:

- `ssao.decode_position` (0x17D92B, mov edi,[ebp+4] / mov eax,[ebp+18h]) to the stage's first pass
  (its apply_pass call, 0x17D93D) or past it (0x17D987, the depth downsample): the original always
  draws the pass (decode_position.ps into $user$frame_position_downsampled, render target 1); the
  build goes past it unless SSDO will draw (options::use_ssdo: quality 3 with r_ssdo), whatever the
  map's ao_radius, since only the SSDO program reads that target, and draws it as the original
  does with SSDO.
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
# (what, r_ambient_occlusion_quality, r_ssdo, the scene view's ao_radius, whether the build draws the pass)
DECODES = (
    ("quality 1, a native map (1.25)", 1, 0, 1.25, False),
    ("quality 2, a native map", 2, 0, 1.25, False),
    ("quality 3 without r_ssdo", 3, 0, 1.25, False),
    ("quality 2 with r_ssdo set (no SSDO below quality 3)", 2, 1, 1.25, False),
    ("quality 1, a radius of 0", 1, 0, 0.0, False),
    ("quality 1, a map switched off (-1.25: 0.26g's technique)", 1, 0, -1.25, False),
    ("quality 2, a map switched off (-1.5)", 2, 0, -1.5, False),
    ("quality 3 without r_ssdo, a map switched off", 3, 0, -1.5, False),
    ("quality 1, a radius that is no number", 1, 0, float("nan"), False),
    ("quality 3 with r_ssdo (the SSDO pass reads the target)", 3, 1, 1.25, True),
    ("quality 3 with r_ssdo, a map switched off", 3, 1, -1.5, True),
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
        for at, size in ((DATA, 0x10000), (STACK, 0x10000), (STUBS, 0x1000)):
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

    def decode(self, quality, ssdo, radius):
        emu = self.emu
        self.word(OPTIONS_SLOT, OPTIONS)
        emu.mem_write(OPTIONS + 0xEC, struct.pack("<I", quality))
        emu.mem_write(OPTIONS + 0x106, bytes([ssdo]))
        emu.mem_write(STAGE + 4, struct.pack("<I", CONTEXT))
        emu.mem_write(STAGE + 0x18, struct.pack("<I", DECODE_EFFECT))
        emu.mem_write(CONTEXT + 0x4170, struct.pack("<I", VIEW))
        emu.mem_write(VIEW + 0x288, struct.pack("<2f", 1.0, radius))
        emu.mem_write(DECODE_EFFECT + 0x5620, struct.pack("<I", 0x77777777))
        emu.mem_write(SP, bytes(range(0x40)))
        regs = {UC_X86_REG_EAX: OPTIONS, UC_X86_REG_EBX: 0x11111101, UC_X86_REG_ECX: 0x55555555,
                UC_X86_REG_EDX: 0x22222222, UC_X86_REG_ESI: 0, UC_X86_REG_EDI: 0x66666666,
                UC_X86_REG_EBP: STAGE}
        out = self.run(DECODE, DECODE_PASS, regs, other_end=DOWNSAMPLE)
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
    for what, quality, ssdo, radius, drawn in DECODES:
        was, now = stock_run.decode(quality, ssdo, radius), build_run.decode(quality, ssdo, radius)
        case(f"{what}: the original draws the position pass", was["end"] == DECODE_PASS and was["technique"] == 0,
             f"{was['end']:#x}, technique {was['technique']:#x}")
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
    if failed:
        raise SystemExit(f"patch 240: {failed} failed")
    print(f"patch 240: {len(PASSES)} passes: the contact twin (technique 2, 3) on a map whose ao_radius is 0 or more, "
          f"0.26g's below 0 with the radius's magnitude sent; registers, flags and stack the original's; the "
          f"compile's three sites hooked; {len(DECODES)} frames: the half-resolution position pass drawn only "
          f"with SSDO")


if __name__ == "__main__":
    main()
