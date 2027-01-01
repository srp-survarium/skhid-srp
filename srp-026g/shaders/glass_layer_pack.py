#!/usr/bin/env python3
"""Split the one-layer glass's G-buffer programs by a mode in place of the screen row, lay the layer
they draw over the frame, and split what is drawn after it at the pane into what is behind and before (#4569).

    glass_layer_pack.py <stock resources.db> <base patches folder> <content packs folder> <new pack folder> [--fills]

--fills: version 3 alone, over the released version 2: the layer's own fills and the
reflection's mark, the three programs that differ from it (FILLS).

Every installed program of gbuffer_pass.ps and of its specular-aa twin that
reads t_transparency, as the packs of LAYERS leave it, ends its test

    see_through = 0.025 < alpha && alpha < 0.975      (kept as it is)
    albedo.a    = see_through ? alpha : 1
    if (see_through && the row is even) discard

This pack's program ends it

    mode        = srp_mode.Load(int3(0, 0, 0)).x                  (Texture2D, slot 125)
    layer       = mode > 0.75,  depth = 0 < mode && mode <= 0.75
    nearest     = srp_nearest.Load(int3(SV_Position.xy, 0)).x     (slot 123)
    opaque      = srp_opaque.Load(int3(SV_Position.xy, 0)).x      (slot 122)
    behind      = SV_Position.w > nearest + (2.5e-4 + nearest * 2^-20) || SV_Position.z > opaque + 3e-8
    albedo.a    = depth ? SV_Position.w : layer ? alpha : 1
    if ((mode > 0) != see_through || layer && behind) discard
    ...
    albedo.rgb  = depth ? SV_Position.w : the program's own

The opaque pass (nothing at slot 125, which reads 0) keeps what is not see-through
with alpha 1, whatever is at the other two slots. One sheet a pixel is drawn over it,
the nearest, and which sheet that is does not depend on the depth buffer's rounding or
on the order of two sheets in one plane. The exe first draws the glass with the mode 0.5,
no depth test and MIN blending into a float target: the depth draw keeps the see-through
texels and writes the view depth, SV_Position.w. Then it draws the glass with the mode 1,
the depth function ALWAYS and that target at slot 123: the layer's draw keeps the
see-through texels, with their alpha, that are in the nearest sheet's plane (within
0.25 mm and 2^-20 of the distance) and not behind the opaque depth at slot 122 (the
depth-stencil's copy; 3e-8 is half a step of its 24 bits), and the last drawn of them
stays. The textures are declared in the code alone: the engine builds a program's texture
table from the reflection, which stays as it was; the input signature differs in the
position's components read. Every other instruction stays where it was, but the write of
albedo.rgb, a move that becomes a choice with the same source: the alpha test's discard is
before the test.

Both programs of the one-layer resolve (olta_blend.ps, the game's) become
sm_4_0/glass_composite.ps, the layer's own fills, which the green of the texel at slot 125
chooses (the source says each); with nothing bound it is the frame as it is. Its reflection
is the same source's with the engine's two textures alone, at the game's slots. It loads
texels and reads no constant, so the game's sampler and constant buffer are not in it.

The reflection's stencil mark (effect_ssr's technique 1, ssr_stencil_mask.ps, the
game's own program on both the game's and patch 440's path) is the game's source with
SRP_GLASS_LAYER: in the layer's run, where the exe binds the mode at slot 125, the frame's
view depth at 123 and the nearest sheet's at 124, it marks the pixels where the two are one,
the glass, so the trace runs on it and not again on every reflective pixel of the view. Its instructions follow
the new ones unchanged, and its reflection is the game's.

The exe draws everything after the water twice when glass is in the frame: before the
pane is laid what is behind it, after it what is in front. Each forward, particle and
distortion program (UNDER's families, as the base patches and the packs of LAYERS leave
them) begins with one test of its fragment:

    rule   = srp_rule.Load(int3(0, 0, 0))                         (slot 122)
    pane   = 0 < srp_pane.Load(int3(SV_Position.xy, 0)).a         (slot 124)
    behind = SV_Position.w > nearest + (2.5e-4 + nearest * 2^-20) (nearest: slot 123)
    if (rule.w != 0 && (pane ? behind ? rule.y : rule.x : rule.z) == 0) discard

The rest of the program is as it was, instruction for instruction, whatever its blend; with
nothing bound every texture reads 0 and nothing is discarded. The programs that write black
alone are left as they are.

The particles lit at half size (offscreen_particle_lighting.ps) read the rule's second texel.
Unbound there, they are drawn at half size as ever, for the pixels without a pane. Bound,
the exe draws them into a target of the scene's size, for the panes' pixels alone: every
read of SV_Position's x and y takes half of it, which is where the same point is in a
half-size target (the program doubles it for the scene's textures). Their resolve gives a pane's pixel its own texel of that target
(slot 125, resolve_particles_copy.ps and resolve_particles.ps), and marks no pane's pixel for
the upsample (resolve_particles_mask2.ps). The volume fog (volume_fog.ps) is one fragment for a whole
ray: it is the fog behind the pane before the pane is laid and the fog in front after. The
distortion's apply (apply_distortion.ps) bends the room before the panes are laid, and the
frame after. These five are the installed programs' sources (the game's, particle-upsample's and
distortion-behind's) with SRP_GLASS_LAYER. Needs Wine and fxc (fxc.sh).
"""
import argparse
import functools
import json
import struct
from pathlib import Path
import subprocess
import sys
import tempfile

from gbuffer_inputs import installed, sha
from post_blend_pack import HERE, STOCK_DB, dxbc_at
from recover import Db, Fxc
from shader_models import chunks, pair

sys.path.insert(0, str(HERE.parent / 'scripts/weapon-decal-uv'))
from dxbc_checksum import checksum  # noqa: E402
from shaders import (INPUT, OUTPUT, Program, dest, float_bits, ins, resources, scalar, store, string,  # noqa: E402
                     swizzled, uint, value)

RESOLVE, MASK, FOG, APPLY = 'olta_blend.ps', 'ssr_stencil_mask.ps', 'volume_fog.ps', 'apply_distortion.ps'
PARTICLES, PARTICLE_COPY, PARTICLE_FILTER, PARTICLE_MARK = (
    'offscreen_particle_lighting.ps', 'resolve_particles_copy.ps', 'resolve_particles.ps', 'resolve_particles_mask2.ps')
# The programs compiled from their source with SRP_GLASS_LAYER: its folder, the defines of what is
# installed, and the slots of the program made.
SOURCES = {
    FOG: ('stock/sm_4_0', [], [0, 1, 122, 123, 124]),
    PARTICLE_COPY: ('stock/sm_4_0', [], [0, 122, 124, 125]),
    PARTICLE_FILTER: ('sm_4_0', [], [0, 1, 2, 122, 124, 125]),
    PARTICLE_MARK: ('stock/sm_4_0', [], [0, 1, 2, 122, 124]),
    APPLY: ('stock/sm_4_0', [('SRP_BEHIND_ONLY', '1')], [0, 1, 2, 122, 123, 124, 125]),
}
GLASS = {'gbuffer_pass.ps': (9058, 498), 'gbuffer_spec_aa.ps': (9058, 498)}
# The families drawn after the layer: their programs installed, and those that are not black alone.
UNDER = {
    'forward_base.ps': (2115, 2115), 'forward_lighting.ps': (900, 900), 'forward_probe_lighting.ps': (225, 225),
    PARTICLES: (21600, 14112),
    'forward_base_subuv.ps': (30, 30), 'forward_base_fire_subuv.ps': (45, 45),
    'forward_fake_translucency.ps': (7, 7), 'forward_sphere_projection.ps': (15, 15),
    'forward_view_angle_dependent.ps': (15, 15), 'forward_volume_cone_base.ps': (30, 30),
    **{f'forward_volume_cone_base_v011w_{n}.ps': (1, 1) for n in range(1, 7)},
    'forward_volume_sphere_base.ps': (15, 15), 'gbuffer_emissive_pass.ps': (149, 68),
    'rain_sprite_drops.ps': (1, 1), 'forward_base_goo_v021d.ps': (1, 1),
    'forward_probe_lighting_goo_v021d.ps': (1, 1),
}
FAMILIES = ({family: installed for family, (installed, _) in (GLASS | UNDER).items()} | {RESOLVE: 2, MASK: 1, FOG: 1})
# And those of the distortion and the particles' resolve, with their packs.
HAZE = {'distortion_base.ps': (60, 60), 'distortion_panner.ps': (30, 30)}
HAZE_FAMILIES = {family: installed for family, (installed, _) in HAZE.items()} | {
    PARTICLE_COPY: 1, PARTICLE_FILTER: 1, PARTICLE_MARK: 1, APPLY: 1}
UNDER |= HAZE
CHANGED = {family: changed for family, (_, changed) in (GLASS | UNDER).items()} | {RESOLVE: 2, MASK: 1} | dict.fromkeys(SOURCES, 1)
# Every pack of release/content.tsv that makes or replaces a program of these families, in its order.
LAYERS = (
    'v021d-material-visibility', 'v021d-vertex-blend', 'v021d-vertex-blend-normal-off',
    'v021d-vertex-blend-normal-on', 'v021d-forward-fog', 'forward-shadow', 'forward-alpha', 'v021d-vertex-alpha',
    'v021d-vertex-alpha-parallax', 'v021d-vertex-blend-consider-off', 'v021d-vertex-blend-parallax',
    'v011e-radar-fog', 'forward-effects', 'lit-subuv', 'particle-shadow', 'london-v042', 'weapon-decal-uv',
    'v021d-goo-fog', 'parallax-near', 'static-detail', 'olta-coverage', 'srgb-albedo', 'specular-aa',
    'grass-edges', 'weather-share',
)
HAZE_LAYERS = ('particle-upsample', 'distortion-behind')
COMPOSITE = HERE / 'sm_4_0/glass_composite.ps'
INPUTS = '69a5bb62e03c5c61b8fc0c4f02ab43692927bb166d4499d40dbd0ae627a25a14'
HAZE_INPUTS = '2b8f33d1e8171fc0463bdde81a9760e3abe2f3c2ec04cff73328f030fe83dd19'
# What the exe binds for a layer's run: to the G-buffer programs the mode, the nearest sheet's view depth
# and the opaque depth.
MODE_SLOT, NEAREST_SLOT, OPAQUE_SLOT = 125, 123, 122
MARK_SLOTS = [123, 124, MODE_SLOT]  # the stencil mark's
# And to what is drawn after the water: the pane's light and opacity, its view depth, what of a draw is kept.
PANE_SLOT, RULE_SLOT = 124, 122
LAYER_MODE = 0.75  # above it the layer's draw, from it down to 0 the depth draw
SAME_PLANE, SAME_PLANE_SHARE = 2.5e-4, 2.0 ** -20  # metres, and of the view depth
OPAQUE_STEP = 3e-8
ADD, AND, DISCARD, ENDIF, EQ, FTOI, FTOU, GE, IEQ, IF, INE = 0, 1, 13, 21, 24, 27, 28, 29, 32, 31, 39
LD, LT, MOV, MOVC, MUL, NE, OR = 45, 49, 54, 55, 56, 57, 60
CUSTOM_DATA, INPUTS_FROM, POSITION, OUTPUT_DECLARED, TEMPORARIES = 53, 95, 100, 101, 0x02000068  # declarations
NEGATED = 0x41
NONZERO = 1 << 18
RESOURCE = 88
# Instructions whose operands are all read, and those that write their first two.
NO_RESULT = {3, 5, 6, 8, DISCARD, IF, 63, 76}
TWO_RESULTS = {38, 77, 78, 81}
BLOCK, BLOCK_END = {IF, 48, 76}, {ENDIF, 22, 23}
# add, and, div, the comparisons, exp, frc, the conversions, log, mad, min, max, mov, movc, mul, not,
# or, the roundings, rsq, sqrt, xor and their integer forms.
COMPONENTWISE = {0, 1, 14, 24, 25, 26, 27, 28, 29, 30, 32, 33, 34, 35, 36, 37, 39, 40, 43, 47, 49, 50, 51, 52, 54,
                 55, 56, 57, 59, 60, 64, 65, 66, 67, 68, 75, 79, 80, 82, 83, 84, 86, 87}
# STAT, as fxc counts them: lt, ge, add and mul are float instructions, ieq and ine int ones, `and` and
# `or` uint ones, ftou and ftoi conversions, if dynamic flow, mov, discard and endif moves; ld is in none.
DECLARED, FLOAT, INT, UINT, DYNAMIC_FLOW, MOVES, CHOICES, CONVERSIONS = 3, 4, 5, 6, 8, 19, 20, 21


def component(dst):
    """The (register, component) a one-component temporary destination writes."""
    for lane in range(4):
        if dst == dest(dst[1], 1 << lane):
            return dst[1], lane
    raise ValueError('expected one temporary component')


def position(signature):
    """Where SV_Position's row is in a signature."""
    row, = [at for at in range(8, 8 + 24 * uint(signature, 0), 24)
            if string(signature, uint(signature, at)).upper() == 'SV_POSITION']
    return row


def starts(op):
    """Where each operand of an instruction starts."""
    at = 1
    token = op[0]
    while token >> 31:
        token = op[at]
        at += 1
    out = []
    while at < len(op):
        out.append(at)
        at, _ = operand(op, at)
    return out


def operands(op):
    """Each operand of an instruction: (the temporary it names or None, how its components are
    selected (0 a mask, 1 a swizzle, 2 one of them), the selection, the temporary components its
    indices read)."""
    return [operand(op, at)[1] for at in starts(op)]


def operand(op, at):
    token = op[at]
    at += 1
    extended = token
    while extended >> 31:
        extended = op[at]
        at += 1
    count, mode, kind = token & 3, token >> 2 & 3, token >> 12 & 255
    if kind == 4:  # an immediate
        return at + (4 if count == 2 else 1), (None, 0, 0, set())
    indices, indexed = [], set()
    for dimension in range(token >> 20 & 3):
        form = token >> 22 + 3 * dimension & 7
        if form not in (0, 2, 3):
            raise ValueError('unexpected operand index')
        if form != 2:
            indices.append(op[at])
            at += 1
        if form != 0:
            at, relative = operand(op, at)
            indexed |= lanes(relative, 15)
    if count != 2:
        if not kind:
            raise ValueError('unexpected temporary operand')
        return at, (None, 0, count, indexed)  # one component, or none
    return at, (None if kind else indices[0], mode, token >> 4 & 255, indexed)


def lanes(named, written):
    """The temporary components an operand names, a swizzle's at the positions `written` only."""
    register, mode, selection, indexed = named
    if register is None:
        return indexed
    chosen = ([lane for lane in range(4) if selection >> lane & 1] if mode == 0
              else [selection >> 2 * lane & 3 for lane in range(4) if written >> lane & 1] if mode == 1
              else [selection & 3])
    return indexed | {(register, lane) for lane in chosen}


def unread(ops, start, lane):
    """Whether nothing from ops[start] on, at the program's top level there, reads the temporary's
    component before an instruction of the top level writes it."""
    depth = 0
    for op in ops[start:]:
        kind = op[0] & 2047
        if kind >= RESOURCE:
            raise ValueError('unexpected declaration')
        named = operands(op)
        results = 0 if kind in NO_RESULT else 2 if kind in TWO_RESULTS else 1
        # A swizzle of a component-wise instruction is read where the result is written.
        mask = named[0][2] & 15 if kind in COMPONENTWISE and named[0][1] == 0 else 15
        if any(lane in lanes(source, mask) for source in named[results:]) or any(
                lane in result[3] for result in named[:results]):
            return False
        if not depth and any(lane in lanes(result, 15) for result in named[:results]):
            return True
        depth += (kind in BLOCK) - (kind in BLOCK_END)
        if depth < 0:
            raise ValueError('expected the test at the top level')
    return True


@functools.cache
def split(dx):
    p = Program(bytes(4) + dx)
    ops = p.ops
    upper, = [i for i, op in enumerate(ops) if float_bits(0.975) in op]
    lo, hi, both, write, row, odd, even, paired, branch, kill, end = ops[upper-1:upper+10]
    alpha = hi[3:5]
    low, high, pair, scratch = (scalar(*component(op[1:3])) for op in (lo, hi, both, row))
    target = dest(0, 8, OUTPUT)
    held = row[1:3]
    signature = p.chunks[b'ISGN']
    if (alpha[0] & ~0xf0 != 0x10000a or
            lo != ins(LT, lo[1:3], value(float_bits(0.025)), alpha) or
            hi != ins(LT, hi[1:3], alpha, value(float_bits(0.975))) or
            both not in (ins(AND, both[1:3], low, high), ins(AND, both[1:3], high, low)) or
            # olta-coverage's write, at the albedo target srgb-albedo put first.
            write != ins(MOVC, target, pair, alpha, value(float_bits(1))) or
            row != ins(FTOU, held, scalar(uint(signature, position(signature) + 16), 1, INPUT)) or
            odd != ins(AND, held, scratch, value(1)) or
            even != ins(IEQ, held, scratch, value(0)) or
            paired[1:3] not in (held, both[1:3]) or
            paired not in (ins(AND, paired[1:3], scratch, pair), ins(AND, paired[1:3], pair, scratch)) or
            branch != ins(IF | NONZERO, scalar(*component(paired[1:3]))) or
            kill != ins(DISCARD | NONZERO, value(0xffffffff)) or end != ins(ENDIF)):
        raise ValueError('unexpected one-layer test')
    if sum(len(op) > 2 and op[1:3] == target for op in ops) != 1:
        raise ValueError('unexpected one-layer registers')
    if sum(op[0] & 2047 in BLOCK for op in ops[:upper]) != sum(op[0] & 2047 in BLOCK_END for op in ops[:upper]):
        raise ValueError('expected the test at the top level')
    # The row's component is free from here on: the program wrote it for the test alone. So is the
    # pair's where the program kept the test's last AND there.
    if not all(unread(ops, upper + 10, component(op[1:3])) for op in (row, paired)):
        raise ValueError('the test\'s result is read after it')
    # The albedo's colour, the one other write of its target, after the test.
    colour, = [i for i, op in enumerate(ops) if i >= upper + 10 and len(op) > 2 and op[1:3] == dest(0, 7, OUTPUT)]
    if ops[colour][0] & 2047 != MOV:
        raise ValueError('unexpected albedo write')
    # The position: the row test read its y. The draws read all four.
    at = position(signature)
    register = uint(signature, at + 16)
    declared, = [op for op in ops if op[0] & 2047 == POSITION and op[2] == register]
    if signature[at + 20] != 15 or declared[1] & ~0xf0 != 0x101002 or declared[3] != 1:
        raise ValueError('unexpected position')
    signature[at + 21] = 15
    declared[1] |= 15 << 4
    # Two temporaries of the test's own. modes: x the mode, then the depth draw (kept up to the
    # colour's write), y the layer's draw, z either, w the nearest sheet's depth.
    modes, work = p.temp(), p.temp()
    depth_draw, layer, drawn, nearest = (scalar(modes, lane) for lane in range(4))
    x, y = scalar(work, 0), scalar(work, 1)
    zero = [0x4002, 0, 0, 0, 0]
    w, z = scalar(register, 3, INPUT), scalar(register, 2, INPUT)

    def literal(number):
        return value(float_bits(number))

    ops[colour] = ins(MOVC, dest(0, 7, OUTPUT), swizzled(modes, 'xxxx'), swizzled(register, 'wwww', INPUT), ops[colour][3:])
    ops[upper+2:upper+10] = [
        ins(LD, dest(modes, 1), zero, [0x107006, MODE_SLOT]),  # t125.xxxx
        ins(LT, dest(modes, 2), literal(LAYER_MODE), depth_draw),
        ins(LT, dest(modes, 4), literal(0), depth_draw),
        ins(GE, dest(modes, 1), literal(LAYER_MODE), depth_draw),
        ins(AND, dest(modes, 1), depth_draw, drawn),
        ins(MOVC, dest(work, 1), layer, alpha, literal(1)),
        ins(MOVC, target, depth_draw, w, x),
        ins(FTOI, dest(work, 3), swizzled(register, 'xyxx', INPUT)),
        ins(MOV, dest(work, 12), zero),
        ins(LD, dest(modes, 8), swizzled(work, 'xyzw'), [0x107006, NEAREST_SLOT]),
        ins(LD, dest(work, 1), swizzled(work, 'xyzw'), [0x107006, OPAQUE_SLOT]),
        ins(MUL, dest(work, 2), nearest, literal(SAME_PLANE_SHARE)),
        ins(ADD, dest(work, 2), y, literal(SAME_PLANE)),
        ins(ADD, dest(work, 2), y, nearest),
        ins(LT, dest(work, 2), y, w),
        ins(ADD, dest(work, 1), x, literal(OPAQUE_STEP)),
        ins(LT, dest(work, 1), x, z),
        ins(OR, dest(work, 1), x, y),
        ins(AND, dest(work, 1), x, layer),
        ins(INE, dest(work, 2), drawn, pair),
        ins(OR, dest(work, 1), x, y),
        ins(DISCARD | NONZERO, x),
    ]
    # The renderer binds the textures itself. Keep the engine's reflection table unchanged.
    textures = [i for i, op in enumerate(ops) if op[0] & 2047 == RESOURCE]
    if not textures or any(ops[i][2] >= OPAQUE_SLOT for i in textures):
        raise ValueError('occupied texture slots')
    ops[textures[-1] + 1:textures[-1] + 1] = [[0x04001858, 0x107000, slot, 0x5555]
                                              for slot in (OPAQUE_SLOT, NEAREST_SLOT, MODE_SLOT)]
    p.original_ops += 3  # STAT's instruction count excludes declarations
    stats = p.chunks[b'STAT']
    for field, change in ((FLOAT, 9), (UINT, 2), (DYNAMIC_FLOW, -1), (MOVES, -1), (CHOICES, 2)):
        store(stats, 4 * field, uint(stats, 4 * field) + change)
    return p.finish()[4:]


def black(dx):
    """Whether a program's one write of its target is zeros."""
    writes = [op for op in Program(bytes(4) + dx).ops if op[0] & 2047 < RESOURCE and op[0] & 2047 != CUSTOM_DATA
              and any(op[at] >> 12 & 255 == OUTPUT for at in starts(op))]
    return writes == [ins(MOV, dest(0, 15, OUTPUT), [0x4002, 0, 0, 0, 0])]


@functools.cache
def split_at_pane(dx, lit):
    """A program drawn after the layer that keeps the fragments the exe's rule asks for. `lit`: the
    half-size particle lighting, drawn at the scene's size too, with a rule of its own."""
    p = Program(bytes(4) + dx)
    ops = p.ops
    if not any(op[0] == TEMPORARIES for op in ops):
        code = next(i for i, op in enumerate(ops) if op[0] & 2047 < RESOURCE and op[0] & 2047 != CUSTOM_DATA)
        ops.insert(code, [TEMPORARIES, 0])
        p.original_ops += 1
    # The position: its x and y for the pixel, its w for the view depth.
    signature = p.chunks[b'ISGN']
    at = position(signature)
    register = uint(signature, at + 16)
    if signature[at + 20] != 15:
        raise ValueError('unexpected position')
    signature[at + 21] |= 11
    declared = [op for op in ops if op[0] & 2047 == POSITION and op[2] == register]
    if declared:
        if declared[0][1] & ~0xf0 != 0x101002 or declared[0][3] != 1:
            raise ValueError('unexpected position')
        declared[0][1] |= 11 << 4
    else:
        if lit or any(INPUTS_FROM <= op[0] & 2047 <= POSITION and op[2] == register for op in ops):
            raise ValueError('unexpected position')
        after = next(i for i, op in enumerate(ops) if OUTPUT_DECLARED <= op[0] & 2047 <= 105 or
                     INPUTS_FROM <= op[0] & 2047 <= POSITION and op[2] > register)
        ops.insert(after, [0x04002064, dest(register, 11, INPUT)[0], register, 1])  # linear noperspective, position
        p.original_ops += 1
        stats = p.chunks[b'STAT']
        store(stats, 4 * DECLARED, uint(stats, 4 * DECLARED) + 1)
    textures = [i for i, op in enumerate(ops) if op[0] & 2047 == RESOURCE]
    if any(ops[i][2] >= RULE_SLOT for i in textures):
        raise ValueError('occupied texture slots')
    after = textures[-1] + 1 if textures else next(i for i, op in enumerate(ops) if INPUTS_FROM <= op[0] & 2047 <= 105)
    ops[after:after] = [[0x04001858, 0x107000, slot, 0x5555] for slot in (RULE_SLOT, NEAREST_SLOT, PANE_SLOT)]
    p.original_ops += 3

    def literal(number):
        return value(float_bits(number))

    rule, work = p.temp(), p.temp()
    in_front, behind, uncovered, bound = (scalar(rule, lane) for lane in range(4))
    x, y, z = (scalar(work, lane) for lane in range(3))
    test = [
        ins(LD, dest(rule, 15), [0x4002, int(lit), 0, 0, 0], [0x107e46, RULE_SLOT]),
        ins(FTOI, dest(work, 3), swizzled(register, 'xyxx', INPUT)),
        ins(MOV, dest(work, 12), [0x4002, 0, 0, 0, 0]),
        ins(LD, dest(work, 4), swizzled(work, 'xyzw'), [0x100006 | 7 << 12 | 0xff << 4, PANE_SLOT]),
        ins(LD, dest(work, 1), swizzled(work, 'xyww'), [0x107006, NEAREST_SLOT]),
        ins(MUL, dest(work, 2), x, literal(SAME_PLANE_SHARE)),
        ins(ADD, dest(work, 2), y, literal(SAME_PLANE)),
        ins(ADD, dest(work, 2), y, x),
        ins(LT, dest(work, 2), y, scalar(register, 3, INPUT)),  # behind the pane
        ins(MOVC, dest(work, 1), y, behind, in_front),
        ins(LT, dest(work, 4), literal(0), z),  # a pane at the pixel
        ins(MOVC, dest(work, 1), z, x, uncovered),
        ins(EQ, dest(work, 1), x, literal(0)),
        ins(NE, dest(work, 2), bound, literal(0)),
        ins(AND, dest(work, 1), x, y),
        ins(DISCARD | NONZERO, x),
    ]
    halved = []
    code = next(i for i, op in enumerate(ops) if op[0] & 2047 < RESOURCE and op[0] & 2047 != CUSTOM_DATA)
    if lit:
        # Where the point is in a half-size target: the position itself there, half of it at full size.
        place = p.temp()
        halved = [
            ins(NE, dest(work, 1), bound, literal(0)),
            ins(MOVC, dest(work, 1), x, literal(0.5), literal(1)),
            ins(MUL, dest(place, 3), swizzled(register, 'xyxx', INPUT), swizzled(work, 'xxxx')),
        ]
        for op in ops[code:]:
            for at in starts(op):
                index = at + 1 + (op[at] >> 31)
                if op[at] >> 12 & 255 != INPUT or op[index] != register:
                    continue
                read = operand(op, at)[1]
                op[at] &= ~(255 << 12)
                op[index] = place
                if any(lane > 1 for _, lane in lanes((place, *read[1:]), 15)):
                    raise ValueError('unexpected read of the position')
    ops[code:code] = test + halved
    stats = p.chunks[b'STAT']
    for field, change in ((FLOAT, 7 + 2 * lit), (UINT, 1), (MOVES, 2), (CHOICES, 2 + lit), (CONVERSIONS, 1)):
        store(stats, 4 * field, uint(stats, 4 * field) + change)
    return p.finish()[4:]


def from_source(family, dx, defines):
    """The installed program's source with SRP_GLASS_LAYER, with the installed reflection."""
    folder, known, slots = SOURCES[family]
    built = []
    for layer in ([], [('SRP_GLASS_LAYER', '1')]):
        program, error = Fxc(1).compile(HERE / folder / family, 'ps_4_0', defines + known + layer)
        if error:
            raise ValueError(error)
        built.append(Program(bytes(4) + program.data))
    game, p = built
    # The compiler's flags are a word of the reflection: particle-upsample's program was built with /WX.
    game.chunks[b'RDEF'][20:24] = Program(bytes(4) + dx).chunks[b'RDEF'][20:24]
    if game.finish()[4:] != dx:
        raise ValueError('not the installed program')
    if (interface(p.finish()[4:])[1] != interface(dx)[1] or
            [op[2] for op in p.ops if op[0] & 2047 == RESOURCE] != slots):
        raise ValueError('unexpected program')
    p.chunks[b'RDEF'] = game.chunks[b'RDEF']
    return p.finish()[4:]


def composite():
    """glass_composite.ps for both shader models, each with the reflection of its build without the
    exe's own textures, one file (shader_models.pair)."""
    models = []
    for model, gather in (('ps_4_0', '0'), ('ps_5_0', '1')):
        built = []
        for reflection in '01':
            program, error = Fxc(1).compile(COMPOSITE, model, [('REFLECTION', reflection), ('GATHER', gather)])
            if error:
                raise ValueError(error)
            built.append(chunks(program.data))
        ours, engine = built
        if any(ours[tag] != engine[tag] for tag in (b'ISGN', b'OSGN')):
            raise ValueError('unexpected composite')
        models.append(container(ours | {b'RDEF': engine[b'RDEF']}))
    return pair(*models)


def container(parts):
    """A DXBC of these chunks, in their order."""
    head, body = 32 + 4 * len(parts), b''.join(struct.pack('<4sI', tag, len(data)) + data for tag, data in parts.items())
    offsets, at = [], head
    for data in parts.values():
        offsets.append(at)
        at += 8 + len(data)
    dx = bytearray(b'DXBC' + bytes(16) + struct.pack('<3I', 1, head + len(body), len(parts)) + struct.pack(f'<{len(parts)}I', *offsets) + body)
    dx[4:20] = checksum(bytes(dx))
    return bytes(dx)


def interface(dx):
    """What the resolve's effect and its vertex program meet a pixel program by: its textures' names and
    slots, and each varying's name, index, register and components."""
    p = Program(bytes(4) + dx)
    textures = sorted((name, slot) for name, _, kind, slot, count in resources(p.chunks[b'RDEF']) if kind == 2)
    varyings = [[(string(rows, uint(rows, at)).upper(), uint(rows, at + 4), uint(rows, at + 16), rows[at + 20])
                 for at in range(8, 8 + 24 * uint(rows, 0), 24)] for rows in (p.chunks[b'ISGN'], p.chunks[b'OSGN'])]
    return textures, varyings


def resolve(dx, over):
    """The composite for a resolve program."""
    if interface(dx) != interface(over):
        raise ValueError('changed shader interface')
    return over


def mask(dx, defines):
    """The game's stencil mark with the layer's test before it."""
    built = []
    for layer in ([], [('SRP_GLASS_LAYER', '1')]):
        program, error = Fxc(1).compile(HERE / 'stock/sm_4_0' / MASK, 'ps_4_0', defines + layer)
        if error:
            raise ValueError(error)
        built.append(Program(bytes(4) + program.data))
    game, p = built
    if game.finish()[4:] != dx:
        raise ValueError('not the game\'s program')
    # Its signature differs in the position's two components read, its code in what is before the game's.
    signature = bytearray(game.chunks[b'ISGN'])
    signature[position(signature) + 21] = 3
    code = [op for op in game.ops if op[0] & 2047 < RESOURCE]
    if (p.chunks[b'ISGN'] != signature or p.chunks[b'OSGN'] != game.chunks[b'OSGN'] or
            p.ops[-len(code):] != code or
            [op[2] for op in p.ops if op[0] & 2047 == RESOURCE] != [0, *MARK_SLOTS]):
        raise ValueError('unexpected stencil mark')
    p.chunks[b'RDEF'] = game.chunks[b'RDEF']
    return p.finish()[4:]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('stock', type=Path)
    parser.add_argument('bases', type=Path)
    parser.add_argument('packs', type=Path)
    parser.add_argument('out', type=Path)
    parser.add_argument('--fills', action='store_true')
    args = parser.parse_args()
    if args.out.exists():
        parser.error(f'{args.out} already exists')
    db = Db(args.stock)
    if args.fills:
        fills(db, args.packs, args.out)
        return
    files = (installed(db, args.packs, FAMILIES, LAYERS, INPUTS, args.bases)
             | installed(db, args.packs, HAZE_FAMILIES, HAZE_LAYERS, HAZE_INPUTS, args.bases))
    over = composite()
    outputs, operations = {}, []
    for path, base in sorted(files.items()):
        at = dxbc_at(base)
        dx = base[at:]
        family, key = path.split('/')[2:]
        if family in GLASS and b't_transparency\0' not in dx:
            if float_bits(0.975).to_bytes(4, 'little') in dx:
                parser.error(f'{path}: a one-layer test without its texture')
            continue
        if family in UNDER and black(dx):
            continue
        try:
            outputs[path] = base[:at] + (resolve(dx, over) if family == RESOLVE
                                         else mask(dx, db.registry.defines(MASK, key)) if family == MASK
                                         else from_source(family, dx, db.registry.defines(family, key)) if family in SOURCES
                                         else split_at_pane(dx, family == PARTICLES) if family in UNDER
                                         else split(dx))
        except ValueError as exc:
            parser.error(f'{path}: {exc}')
        operations.append({'op': 'replace_file', 'path': path, 'base_sha256': sha(base)})
    counts = {family: sum(path.split('/')[2] == family for path in outputs) for family in CHANGED}
    if counts != CHANGED:
        parser.error(f'unexpected number of programs, {counts}')
    write(args.out, '2', 'One-layer glass split by the mode texture at slot 125, not by row, the nearest '
          'sheet of a pixel drawn by its view depth and laid over the frame, its reflections traced '
          'on the glass alone, and what is drawn after it split at the pane into behind and before. ',
          LAYERS + HAZE_LAYERS, outputs, operations)


def write(out, version, what, requires, outputs, operations):
    pack = {
        'format_version': 1, 'id': 'glass-layer', 'version': version, 'target_build': '0.26g',
        'description': f'{what}Built by srp-026g/shaders/glass_layer_pack.py. '
                       f'SHA-256 of all {len(outputs)} resources in path order ' + sha(b''.join(outputs.values())),
        'base_db_sha256': STOCK_DB, 'requires': requires, 'operations': operations,
    }
    for path, data in outputs.items():
        target = out / 'files' / path
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_bytes(data)
    manifest = out / 'pack.json'
    manifest.write_text(json.dumps(pack, indent=2) + '\n')
    print(f'{manifest}: {sha(manifest.read_bytes())}')


def fills(db, packs, out):
    """Version 3: the fills and the mark, over version 2's."""
    released, over = packs / 'glass-layer-2/files', composite()
    outputs, operations = {}, []
    for family in (RESOLVE, MASK):
        with tempfile.TemporaryDirectory() as work:
            subprocess.run([db.dbgrab, db.path, 'get', f'shaders/sm_4_0/{family}/', work], check=True, stdout=subprocess.DEVNULL)
            game = {file.name.split('__', 3)[-1]: file.read_bytes() for file in Path(work).iterdir()}
        for file in sorted((released / 'shaders/sm_4_0' / family).iterdir()):
            path, last, base = str(file.relative_to(released)), file.read_bytes(), game[file.name]
            at = dxbc_at(base)
            outputs[path] = base[:at] + (resolve(base[at:], over) if family == RESOLVE
                                         else mask(base[at:], []))  # its one permutation has no macro
            operations.append({'op': 'replace_file', 'path': path, 'base_sha256': sha(last)})
    write(out, '3', 'The glass layer\'s own fills (exe patch 447): what the run no longer copies is told by the '
          'nearest sheet\'s view depth, and the look says which part of the screen can show glass. ',
          ('glass-layer',), outputs, operations)


if __name__ == '__main__':
    main()
