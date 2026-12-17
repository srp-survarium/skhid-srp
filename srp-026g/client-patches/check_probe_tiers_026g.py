#!/usr/bin/env python3
"""Run patch 203's probe draw (the Rust patch `probe_tiers`) in the default
build beside the original, on School's (v0.69) tiered probes, and read what
each pass's pixel program receives.

    python check_probe_tiers_026g.py <original survarium.exe> [--show]

Requires Python `unicorn`. The exe's sections are loaded as they are, and
stage_ambient_lighting::render_environment_probes (0x180980) runs its loop
over a made-up frame's sorted probes from its head (0x180B54) to its end
(0x181652): the game's own code computes each probe's constants and sets
them through the stage's handles (named by the stage's constructor,
0x17F8E0..0x18010E) into a constant buffer laid out as the tier programs'
($Globals of environment_probe_tier_falloff_*: inner_radius at 316,
light_range at 328). apply_pass (0x3D7230), the geometry (0x3D1740), the
textures (0x3D6960), the draw (0x3C92F0) and stage_ambient_lighting's
clear_surfaces (0x180820) are stand-ins that record what they are given; a
draw records the technique, the bound render targets and the buffer's
bytes as the GPU would read them.

Each probe is made as the game makes it: the render probe's constructor's
tie-breaker (+380h: a hash of the probe's address, 0 to 0.1, 0x1C2F2E) and
set_properties adding it to the radius (+320h) and to the radius less the
side width (+324h, 0x1C370F) run on the probe at its address.

- The original: every probe drawn natively (techniques 0 and 1, the mask
  first); light_range is 0.98 (radius + tie), inner_radius radius - side
  width + tie - 0.05. The fraction of the radius the 0.69d converter packs
  the falloff into (`-(1024 detail + 1 + K + (c + 0.5) / 1024)`) does not
  survive the tie: decoded as the tier programs of
  three-maps-021-lighting@25 decoded it, most probes come out with
  another shape, power or gradient.
- The build: the globals natively, then the local tier's weight, damp and
  light runs (techniques 2/3, 4/5, 6/7, the mask before each probe's
  passes), rt 32 alone for the weights, then the detail tier's three runs,
  then clear_surfaces and the loop's targets again. Every tiered pass
  receives light_range = c (shape + 4 gradient + 8 x 20 x power) and
  inner_radius = the side width: exactly the probe's, whatever its tie.
  The global probes' passes receive the original's bytes.
- A scene without the 0.69d marker: the build's draws are the original's,
  byte for byte.
"""
import os
import struct
import sys

from unicorn import Uc, UC_ARCH_X86, UC_MODE_32, UC_PROT_ALL, UC_HOOK_CODE
from unicorn.x86_const import (UC_X86_REG_EAX, UC_X86_REG_EBX, UC_X86_REG_ECX, UC_X86_REG_EDX, UC_X86_REG_ESI,
                               UC_X86_REG_EDI, UC_X86_REG_EBP, UC_X86_REG_ESP, UC_X86_REG_EIP)

if len(sys.argv) > 1:
    os.environ.setdefault("SRP_026G_EXE", sys.argv[1])
import hooks_026g
import patch_026g as base

HEAD, END = 0x180B54, 0x181652               # the loop's head (mov eax,[ecx+16CF4h]) and the function's end
TIE_FROM, TIE_TO = 0x1C2F2E, 0x1C2FAC         # the constructor's tie-breaker (ESI the probe)
PROPS_FROM, PROPS_TO = 0x1C370F, 0x1C373A     # set_properties adding it (EBX the probe)
APPLY, GEOMETRY, TEXTURE, DRAW, CLEAR = 0x3D7230, 0x3D1740, 0x3D6960, 0x3C92F0, 0x180820
MASK_TRANSFORM = 0x149D10                     # the light mask's vertex constants (the context's own handles)
BACKEND_GLOBAL = 0x2260490
THREAD_SLOT = 0x870118

HEAP, STUBS, STACK, BIG = 0x30000000, 0x31000000, 0x32000000, 0x34000000
DEVICE, TABLE, CBUF, CBDATA = HEAP, HEAP + 0x4000, HEAP + 0x4400, HEAP + 0x5000
STAGE, CTX, VIEW, LIST = HEAP + 0x6000, HEAP + 0x8000, HEAP + 0x10000, HEAP + 0x40000
HANDLES, RT32 = HEAP + 0x41000, HEAP + 0x43000
RT_TABLE = HEAP + 0x44000
PROBES = HEAP + 0x100000                     # one probe a 0x1000 page, at an address of its own
SP = STACK + 0x8000
EBP = SP + 0x400
GEN = 5
CBUF_SIZE = 0x200
TARGETS = (0x3131, 0x3434, 0, 0)             # the loop's own: accum_diffuse, accum_specular
RT32_VIEW = 0x3232
MARKER_069D, MARKER_NATIVE = 33002.0, 30.0

# The tier programs' $Globals (three-maps-021-lighting's environment_probe_tier_falloff_*, fxc's RDEF):
# name -> (stage handle offset, buffer offset, size)
LAYOUT = {
    "s_eye_ray_corner": (0xF0, 112, 12),
    "world_to_outer_probe": (0x154, 128, 64),
    "world_to_inner_probe": (0x150, 192, 64),
    "color_parameters": (0x110, 256, 16),
    "outer_cube_side_sizes": (0x134, 272, 12),
    "inner_cube_side_sizes": (0x138, 288, 12),
    "probe_location": (0x104, 304, 12),
    "inner_radius": (0x108, 316, 4),
    "num_mips": (0x10C, 320, 4),
    "probe_index": (0x158, 324, 4),
    "light_range": (0x100, 328, 4),
}
NOT_IN_PROGRAM = (0x15C,)                     # probes_blend_factor: no blend_to texture here

# School (v0.69)'s tiered probes as the 0.69d converter writes them (projects/v069d_level_02/day_2,
# resource-porter `tiered_probe_radius`): name, radius, side width, scale, position; then its code
# c = shape + 4 gradient + 8 x 20 x power (0 a box, 1 a cylinder, 2 a sphere).
F32 = lambda x: struct.unpack("<f", struct.pack("<f", x))[0]
SCHOOL = [
    ("insidefloor1_3", -23.156738, 0.3, (2.483, 2.357, 21.471), (30.0, 20.0, 110.0)),
    ("school_yard(2)", -27.160645, 0.5, (3.112, 3.159, 17.777), (12.0, 13.0, 90.0)),
    ("school_yard(1)", -27.316895, 0.5, (3.19, 3.135, 17.777), (18.0, 13.0, 90.0)),
    ("insidefloor2_3(26)", -68.316895, 0.2, (3.68, 4.902, 2.298), (36.0, 21.0, 120.0)),
    ("yard_podval_center", -72.939941, 2.0, (6.147, 6.147, 6.147), (0.0, 8.0, 60.0)),
    ("insidefloor2_3(13)", -55.156738, 0.2, (4.685, 2.326, 6.596), (40.0, 22.0, 128.0)),
    ("insidefloor2_3(7)", -1087.160645, 0.2, (3.616, 5.665, 2.392), (38.0, 22.0, 126.0)),
    ("floor3_2(18)", -1102.316895, 0.3, (2.246, 4.553, 2.36), (25.0, 26.0, 100.0)),
    ("insidefloor2_3(23)", -1132.160645, 0.2, (2.067, 2.48, 1.911), (44.0, 22.0, 124.0)),
]
GLOBAL = ("environment_global", 120.0, 0.5, (60.0, 40.0, 60.0), (30.0, 20.0, 100.0))

failed = 0


def check(ok, what):
    global failed
    failed += not ok
    print(f"  {'ok' if ok else 'FAIL'}  {what}")


def intended(radius):
    """The converter's code and tier of a tiered radius (exact, from the config's value)."""
    detail = radius <= -1024.0
    frac = -radius - int(-radius)
    return int(frac * 1024), detail


def as_program_25(light_range, inner_radius):
    """What three-maps-021-lighting@25's environment_probe_tier_falloff_* made of them (their DXBC:
    radius = light_range x 1.020408, the code floor(frac(-radius) x 1024), the side width
    radius - (inner_radius + 0.05)), in single precision as the GPU."""
    radius = F32(light_range * F32(1.0 / 0.98))
    code = int(F32(F32(-radius) - int(F32(-radius)) if -radius >= 0 else 0) * 1024.0)
    return code, F32(radius - F32(inner_radius + F32(0.05)))


def describe(code):
    shape = ("box", "cylinder", "sphere", "shape 3")[code % 4]
    return f"{shape}{' gradient' if code >> 2 & 1 else ''} power {(code >> 3) * 0.05:.2f}"


class Frame:
    def __init__(self, data):
        self.emu = emu = Uc(UC_ARCH_X86, UC_MODE_32)
        for _, rva, vsize, raw, rsize, _ in base.Headers(data).sections(data):
            start = base.IMAGE_BASE + rva
            emu.mem_map(start, (max(vsize, rsize) + 0xFFF) & ~0xFFF, UC_PROT_ALL)
            emu.mem_write(start, bytes(data[raw:raw + min(rsize, vsize or rsize)]))
        emu.mem_map(HEAP, 0x200000, UC_PROT_ALL)
        emu.mem_map(STUBS, 0x10000, UC_PROT_ALL)
        emu.mem_map(STACK, 0x10000, UC_PROT_ALL)
        emu.mem_map(BIG, 0x130000, UC_PROT_ALL)      # what the context's +416Ch points to (+126154h read)
        self.u32(THREAD_SLOT, STUBS + 0x80)          # GetCurrentThreadId: 1
        emu.mem_write(STUBS + 0x80, b"\xB8\x01\x00\x00\x00\xC3")
        for at, fn in ((APPLY, self.apply), (GEOMETRY, self.geometry), (TEXTURE, self.texture),
                       (DRAW, self.draw), (CLEAR, self.clear), (MASK_TRANSFORM, self.geometry)):
            emu.hook_add(UC_HOOK_CODE, fn, begin=at, end=at)
        self.events = []

    def count_saves(self):
        """Count the machine saves of the linked entries, including the native
        frame immediately after returning from the last tier."""
        counts = [0, 0]
        for index, site in enumerate((0x181109, 0x181639)):
            assert self.emu.mem_read(site, 1) == b"\xe9"
            entry = (site + 5 + self.u32(site + 1)) & 0xFFFFFFFF
            save = entry + hooks_026g.save_call(bytes(self.emu.mem_read(entry, 96)))

            def hit(*_, index=index):
                counts[index] += 1

            self.emu.hook_add(UC_HOOK_CODE, hit, begin=save, end=save)
        return counts

    def u32(self, at, value=None):
        if value is None:
            return struct.unpack("<I", self.emu.mem_read(at, 4))[0]
        self.emu.mem_write(at, struct.pack("<I", value & 0xFFFFFFFF))

    def f32(self, at, value=None):
        if value is None:
            return struct.unpack("<f", self.emu.mem_read(at, 4))[0]
        self.emu.mem_write(at, struct.pack("<f", value))

    def ret(self, emu, pops, eax=None):
        esp = emu.reg_read(UC_X86_REG_ESP)
        if eax is not None:
            emu.reg_write(UC_X86_REG_EAX, eax)
        emu.reg_write(UC_X86_REG_EIP, self.u32(esp))
        emu.reg_write(UC_X86_REG_ESP, esp + 4 + pops)

    def apply(self, emu, *_):
        """res_effect::apply_pass (EAX the effect): the effect's technique; the handles stay bound."""
        effect = emu.reg_read(UC_X86_REG_EAX)
        self.applied = (effect, self.u32(effect + 0x5620))
        self.ret(emu, 0, eax=1)

    def geometry(self, emu, *_):
        self.ret(emu, 4)

    def texture(self, emu, *_):
        self.ret(emu, 0xC, eax=0)

    def clear(self, emu, *_):
        """stage_ambient_lighting::clear_surfaces (thiscall): rt 32 to 1, rt 33 to 0, rt 33 bound."""
        self.events.append(("clear", emu.reg_read(UC_X86_REG_ECX)))
        self.ret(emu, 0)

    def draw(self, emu, *_):
        effect, technique = self.applied
        targets = tuple(self.u32(DEVICE + 0x298C + 4 * i) for i in range(4))
        self.events.append(("draw", effect, technique, targets, bytes(emu.mem_read(CBDATA, CBUF_SIZE))))
        self.ret(emu, 0xC)

    def make_probe(self, at, radius, side_width, scale, position):
        """The render probe at `at` as the game makes it: the constructor's tie-breaker, the
        properties' radius and radius less the side width, set_properties adding the tie."""
        emu = self.emu
        emu.mem_write(at, bytes(0x1000))
        emu.reg_write(UC_X86_REG_ESI, at)
        emu.reg_write(UC_X86_REG_ECX, 0)
        emu.reg_write(UC_X86_REG_ESP, SP - 0x100)
        emu.emu_start(TIE_FROM, TIE_TO)
        self.f32(at + 0x320, radius)
        self.f32(at + 0x324, F32(F32(radius) - F32(side_width)))
        emu.reg_write(UC_X86_REG_EBX, at)
        emu.emu_start(PROPS_FROM, PROPS_TO)
        sx, sy, sz = scale
        inner = [max(s - side_width, 0.01) for s in scale]
        emu.mem_write(at + 0x234, struct.pack("<16f", sx, 0, 0, 0, 0, sy, 0, 0, 0, 0, sz, 0, *position, 1))
        emu.mem_write(at + 0x274, struct.pack("<16f", inner[0], 0, 0, 0, 0, inner[1], 0, 0, 0, 0, inner[2], 0,
                                              *position, 1))
        emu.mem_write(at + 0x314, struct.pack("<3f", *position))
        emu.mem_write(at + 0x328, struct.pack("<2f", 1.0, 1.0))      # diffuse, specular multipliers
        emu.mem_write(at + 0x33A, bytes([0, 1]))                     # no smart attenuation, affect_diffuse
        self.u32(at + 0x33C, 1)                                      # a box
        self.u32(at + 0x35C, 7)                                      # its mips
        for texture in (0x36C, 0x370, 0x374, 0x378):
            self.u32(at + texture, 0)
        return self.f32(at + 0x380)

    def run(self, probes, marker):
        """The loop over `probes` [(radius, side width, scale, position)] in a scene with `marker`."""
        emu = self.emu
        emu.mem_write(HEAP, bytes(0x100000))
        self.events = []
        self.u32(BACKEND_GLOBAL, DEVICE)
        self.u32(DEVICE + 0x2A3C, GEN)
        self.u32(DEVICE + 0x16E4, TABLE)
        self.u32(TABLE + 0x310, TABLE + 0x100)
        self.u32(TABLE + 0x100, CBUF)
        self.u32(CBUF + 0x58, CBDATA)
        self.u32(CBUF + 0x5C, CBUF_SIZE)
        for i, view in enumerate(TARGETS):
            self.u32(DEVICE + 0x298C + 4 * i, view)
        for name, (handle, offset, size) in LAYOUT.items():
            h = HANDLES + handle * 0x10
            emu.mem_write(h + 0x10, struct.pack("<HHHH", 0x100 + size if size == 64 else size, 1, 0, offset))
            self.u32(h + 0x28, GEN)
            self.u32(STAGE + handle, h)
        for handle in NOT_IN_PROGRAM:
            h = HANDLES + handle * 0x10
            emu.mem_write(h + 0x10, struct.pack("<HHHH", 4, 1, 0xFFFF, 0))
            self.u32(STAGE + handle, h)
        self.u32(STAGE + 0x4, CTX)
        for i in range(17):                                          # the mask (+10h), then the sixteen effects
            self.u32(STAGE + 0x10 + 4 * i, BIG + 0x10000 + i * 0x6000)
        self.u32(CTX + 0x416C, BIG)
        self.u32(CTX + 0x119C, RT_TABLE)
        self.u32(RT_TABLE + 0x1498, RT32)
        self.u32(RT32 + 0x14, RT32_VIEW)
        self.u32(VIEW + 0x16CF4, LIST)
        self.u32(VIEW + 0x16CF8, LIST + 4 * len(probes))
        self.f32(VIEW + 0x280, marker)
        self.f32(VIEW + 0x290, 1.0)
        self.f32(VIEW + 0x294, 1.0)
        ties = []
        for i, (radius, side_width, scale, position) in enumerate(probes):
            at = PROBES + i * 0x7000 + 0x40 * i
            ties.append(self.make_probe(at, radius, side_width, scale, position))
            self.u32(LIST + 4 * i, at)
        sp = SP
        emu.mem_write(sp, bytes(0x300))
        self.u32(sp + 0x44, VIEW)
        self.u32(sp + 0x60, CTX + 0x53A8)
        self.u32(EBP + 8, STAGE)
        regs = {UC_X86_REG_EAX: 0, UC_X86_REG_EBX: STAGE, UC_X86_REG_ECX: VIEW, UC_X86_REG_EDX: 0,
                UC_X86_REG_ESI: 0, UC_X86_REG_EDI: 0, UC_X86_REG_EBP: EBP, UC_X86_REG_ESP: sp}
        for reg, value in regs.items():
            emu.reg_write(reg, value)
        emu.emu_start(HEAD, END, count=5_000_000)
        return ties, self.events


def constants(cb):
    lr, = struct.unpack_from("<f", cb, 328)
    inner, = struct.unpack_from("<f", cb, 316)
    return lr, inner


MASK = BIG + 0x10000                          # the stage's +10h: the light mask's effect


def summary(events):
    """The draws as (what, technique, targets, (light_range, inner_radius)), the clears as ("clear",)."""
    out = []
    for e in events:
        if e[0] == "clear":
            out.append(("clear",))
        else:
            _, effect, technique, targets, cb = e
            out.append(("mask" if effect == MASK else "pass", technique, targets, constants(cb)))
    return out


def main():
    if len(sys.argv) < 2:
        sys.exit(__doc__)
    show = "--show" in sys.argv
    original = open(sys.argv[1], "rb").read()
    school = sorted(SCHOOL, key=lambda p: -p[1])                 # the sort: largest radius first
    probes = [GLOBAL[1:]] + [p[1:] for p in school]
    names = [GLOBAL[0]] + [p[0] for p in school]
    local = [p for p in school if p[1] > -1024.0]
    detail = [p for p in school if p[1] <= -1024.0]

    stock = Frame(original)
    ties, events = stock.run(probes, MARKER_069D)
    draws = [e for e in events if e[0] == "draw"]
    check(len(draws) == 3 * len(probes) and all(d[2] == (0, 0, 1)[i % 3] for i, d in enumerate(draws)),
          f"the original: {len(probes)} probes, each its mask and its two passes (techniques 0, 1)")
    wrong = 0
    print("  the original's constants, and three-maps-021-lighting@25's decoding of them:")
    for i, (name, (radius, side_width, _, _)) in enumerate(zip(names, probes)):
        if radius >= 0:
            continue
        lr, inner = constants(draws[3 * i + 1][4])
        want, _ = intended(radius)
        got, sw = as_program_25(lr, inner)
        wrong += got != want
        if show or got != want:
            print(f"    {name:20s} tie {ties[i]:.4f}: light_range {lr:.4f} inner_radius {inner:.4f} -> "
                  f"{describe(got)}, side width {sw:.3f} (the probe's: {describe(want)}, {side_width})")
    check(all(0.0 <= t < 0.1 for t in ties) and len(set(ties)) == len(ties),
          f"the tie-breakers: {', '.join(f'{t:.4f}' for t in ties)} (0 to 0.1, one a probe)")
    check(all(abs(as_program_25(*constants(draws[3 * i + 1][4]))[1] - p[1]) < 1e-3
              for i, p in enumerate(probes) if p[0] < 0),
          "the side width reaches @25 exact (the tie is in both radii)")
    check(wrong > 0, f"@25's decoding of the original's light_range: {wrong} of {len(school)} probes drawn "
          "with another shape, power or gradient (the tie in the radius's fraction)")

    # Rudnya (v0.69) as revision 75 has it (projects/v069d_level_01/day_2): the converter's earlier
    # radius -(shape + 0.25 + 0.5 / (1 + R)), drawn by environment_probe_tier_* (three-maps-021-lighting
    # @16 to @26: a cylinder where -light_range / 0.98 >= 2, the side width radius - (inner_radius + 0.05))
    rudnya = [("church(8)", -2.363210, 0.2, (1.6, 6.0, 1.6), (10.0, 30.0, 10.0)),
              ("church(9)", -2.373939, 0.2, (1.4, 4.0, 1.4), (10.0, 36.0, 10.0)),
              ("house(34)", -1.395044, 0.1, (4.0, 2.5, 3.0), (60.0, 20.0, -50.0)),
              ("house(31)", -1.386069, 0.3, (4.0, 2.5, 3.0), (70.0, 20.0, -50.0))]
    r_ties, r_events = Frame(original).run([GLOBAL[1:]] + [p[1:] for p in rudnya], 33001.0)
    r_draws = [e for e in r_events if e[0] == "draw"]
    cylinders = []
    for i, p in enumerate(rudnya, 1):
        lr, inner = constants(r_draws[3 * i + 1][4])
        radius = F32(lr * F32(1.0 / 0.98))
        cylinders.append((-radius >= 2.0, abs(radius - (inner + 0.05) - p[2]) < 1e-3, -radius))
    check([c[0] for c in cylinders] == [True, True, False, False] and all(c[1] for c in cylinders),
          "Rudnya's probes as revision 75 draws them: church(8) and church(9) cylinders, the houses boxes, "
          f"each with its side width (-radius {', '.join(f'{c[2]:.3f}' for c in cylinders)}, ties "
          f"{', '.join(f'{t:.4f}' for t in r_ties[1:])}; the tie at most 0.1: a cylinder's above 2.26, a box's below 1.4)")

    code = open(base.default_bin("section"), "rb").read()
    built, _ = base.build(original, "section", code, None, open(base.late_join_bin(), "rb").read())
    ours = Frame(bytes(built))
    saves = ours.count_saves()
    o_ties, o_events = ours.run(probes, MARKER_069D)
    check(saves == [6 * len(school), 3 * len(school)],
          f"only the tiered probe passes enter Rust for technique and done (saves {saves})")
    check(o_ties == ties, "the build's probes the original's, their tie-breakers too")
    got = summary(o_events)
    if show:
        for e in got:
            print("   ", e)
    s_draws = summary(events)
    weights = (RT32_VIEW, 0, 0, 0)
    expect = s_draws[:3]                                       # the global probe, natively
    for tier in (local, detail):
        expect.append(("clear",))
        for run, targets in (((2, 3), weights), ((4, 5), TARGETS), ((6, 7), TARGETS)):
            for p in tier:
                code_, _ = intended(p[1])
                sent = (float(code_), p[2])
                expect.append(("mask", 0, targets, None))
                expect += [("pass", t, targets, sent) for t in run]
    expect.append(("clear",))

    def same(a, b):
        if a[0] != b[0] or a[0] == "clear":
            return a[0] == b[0]
        if a[1:3] != b[1:3]:
            return False
        if b[3] is None or a[0] == "mask":
            return True
        return a[3][0] == b[3][0] and abs(a[3][1] - b[3][1]) < 5e-4
    first_bad = next((i for i, (a, b) in enumerate(zip(got, expect)) if not same(a, b)), None)
    check(len(got) == len(expect) and first_bad is None,
          f"the build: the global natively, then the local tier's {len(local)} and the detail tier's {len(detail)} "
          "probes, each tier weight (rt 32 alone), damp and light, a clear before each tier and after the last"
          + ("" if first_bad is None else f" (event {first_bad}: {got[first_bad]} where {expect[first_bad]})"))
    check(got[:3] == s_draws[:3], "the global probe's mask and passes: the original's bytes")
    tiered = [e for e in got if e[0] == "pass" and e[1] >= 2]
    check(len(tiered) == 6 * len(school) and all(e[3][0] == int(e[3][0]) for e in tiered),
          f"every tiered pass ({len(tiered)}) receives its probe's code as light_range and its side width as "
          "inner_radius, whatever its tie")

    s_native = Frame(original).run(probes, MARKER_NATIVE)[1]
    saves[:] = [0, 0]
    o_native = ours.run(probes, MARKER_NATIVE)[1]
    check(saves == [0, 0], f"no technique or done saves on the next native frame (saves {saves})")
    check(o_native == s_native, f"a scene without the 0.69d marker: the build's {len(o_native)} draws the "
          "original's, byte for byte")
    sys.exit(1 if failed else 0)


if __name__ == "__main__":
    main()
