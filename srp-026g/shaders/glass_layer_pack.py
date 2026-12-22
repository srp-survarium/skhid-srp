#!/usr/bin/env python3
"""Split the one-layer glass's G-buffer programs by a mode in place of the screen row, and lay the
layers they draw over the kept frame (#4569).

    glass_layer_pack.py <stock resources.db> <content packs folder> <new pack folder>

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
sm_4_0/glass_composite.ps, which the mode at slot 125 gives three forms: a step adds the
lit layer to the prefix of the layers before it (slot 124) by the albedo's alpha where
that is a see-through texel's, the last fill lays the prefix over the kept frame (slot
123), and with nothing bound it is the frame as it is. Its reflection is the same source's
with the engine's two textures alone, at the game's slots. It loads texels and reads no
constant, so the game's sampler and constant buffer are not in it.

The reflection's stencil mark (effect_ssr's technique 1, ssr_stencil_mask.ps, the
game's own program on both the game's and patch 440's path) is the game's source with
SRP_GLASS_LAYER: in the layer's run, where the exe binds the mode at slot 125 and the
albedo at slot 124, it marks the see-through texels alone, so the trace runs on the
glass and not again on every reflective pixel of the view. Its instructions follow
the new ones unchanged, and its reflection is the game's. Needs Wine and fxc (fxc.sh).
"""
import argparse
import functools
import json
from pathlib import Path
import sys

from gbuffer_inputs import MATERIAL_PACKS, installed, sha
from post_blend_pack import HERE, STOCK_DB, dxbc_at
from recover import Db, Fxc

sys.path.insert(0, str(HERE.parent / 'scripts/weapon-decal-uv'))
from shaders import (INPUT, OUTPUT, Program, dest, float_bits, ins, resources, scalar, store, string,  # noqa: E402
                     swizzled, uint, value)

RESOLVE, MASK = 'olta_blend.ps', 'ssr_stencil_mask.ps'
FAMILIES = {'gbuffer_pass.ps': 9058, 'gbuffer_spec_aa.ps': 9058, RESOLVE: 2, MASK: 1}
CHANGED = {'gbuffer_pass.ps': 498, 'gbuffer_spec_aa.ps': 498, RESOLVE: 2, MASK: 1}
# Every pack of release/content.tsv that makes or replaces a program of the four families.
LAYERS = MATERIAL_PACKS + ('parallax-near', 'static-detail', 'olta-coverage', 'srgb-albedo', 'specular-aa',
                           'grass-edges')
COMPOSITE = HERE / 'sm_4_0/glass_composite.ps'
INPUTS = 'dab90da25f4fab4ba4321156e1236aab0b9e0c0dc9d9d3a4c34d39c9403d7cce'
# What the exe binds for a layer's run: to the G-buffer programs the mode, the nearest sheet's view depth
# and the opaque depth, to the stencil mark the mode and the albedo, to the composite the mode, the prefix
# and the kept frame.
MODE_SLOT, ALBEDO_SLOT, PREFIX_SLOT, NEAREST_SLOT, KEPT_SLOT, OPAQUE_SLOT = 125, 124, 124, 123, 123, 122
LAYER_MODE = 0.75  # above it the layer's draw, from it down to 0 the depth draw
SAME_PLANE, SAME_PLANE_SHARE = 2.5e-4, 2.0 ** -20  # metres, and of the view depth
OPAQUE_STEP = 3e-8
ADD, AND, DISCARD, ENDIF, FTOI, FTOU, GE, IEQ, IF, INE = 0, 1, 13, 21, 27, 28, 29, 32, 31, 39
LD, LT, MOV, MOVC, MUL, OR = 45, 49, 54, 55, 56, 60
POSITION = 100  # dcl_input_ps_siv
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
FLOAT, UINT, DYNAMIC_FLOW, MOVES, CHOICES = 4, 6, 8, 19, 20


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


def operands(op):
    """Each operand of an instruction: (the temporary it names or None, how its components are
    selected (0 a mask, 1 a swizzle, 2 one of them), the selection, the temporary components its
    indices read)."""
    at = 1
    token = op[0]
    while token >> 31:
        token = op[at]
        at += 1
    out = []
    while at < len(op):
        at, named = operand(op, at)
        out.append(named)
    return out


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


def composite():
    """glass_composite.ps, with the reflection of its build without the exe's three textures."""
    built = []
    for reflection in (0, 1):
        program, error = Fxc(1).compile(COMPOSITE, 'ps_4_0', [('REFLECTION', str(reflection))])
        if error:
            raise ValueError(error)
        built.append(Program(bytes(4) + program.data))
    p, engine = built
    if ([op[2] for op in p.ops if op[0] & 2047 == RESOURCE] != [0, 1, KEPT_SLOT, PREFIX_SLOT, MODE_SLOT] or
            [op[2] for op in engine.ops if op[0] & 2047 == RESOURCE] != [0, 1] or
            any(p.chunks[tag] != engine.chunks[tag] for tag in (b'ISGN', b'OSGN'))):
        raise ValueError('unexpected composite')
    p.chunks[b'RDEF'] = engine.chunks[b'RDEF']
    return p.finish()[4:]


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
            [op[2] for op in p.ops if op[0] & 2047 == RESOURCE] != [0, ALBEDO_SLOT, MODE_SLOT]):
        raise ValueError('unexpected stencil mark')
    p.chunks[b'RDEF'] = game.chunks[b'RDEF']
    return p.finish()[4:]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('stock', type=Path)
    parser.add_argument('packs', type=Path)
    parser.add_argument('out', type=Path)
    args = parser.parse_args()
    if args.out.exists():
        parser.error(f'{args.out} already exists')
    db = Db(args.stock)
    files = installed(db, args.packs, FAMILIES, LAYERS, INPUTS)
    over = composite()
    outputs, operations = {}, []
    for path, base in files.items():
        at = dxbc_at(base)
        dx = base[at:]
        family, key = path.split('/')[2:]
        if family not in (RESOLVE, MASK) and b't_transparency\0' not in dx:
            if float_bits(0.975).to_bytes(4, 'little') in dx:
                parser.error(f'{path}: a one-layer test without its texture')
            continue
        try:
            outputs[path] = base[:at] + (resolve(dx, over) if family == RESOLVE
                                         else mask(dx, db.registry.defines(MASK, key)) if family == MASK
                                         else split(dx))
        except ValueError as exc:
            parser.error(f'{path}: {exc}')
        operations.append({'op': 'replace_file', 'path': path, 'base_sha256': sha(base)})
    counts = {family: sum(path.split('/')[2] == family for path in outputs) for family in CHANGED}
    if counts != CHANGED:
        parser.error(f'unexpected number of programs, {counts}')
    pack = {
        'format_version': 1, 'id': 'glass-layer', 'version': '1', 'target_build': '0.26g',
        'description': 'One-layer glass split by the mode texture at slot 125, not by row, the nearest '
                       'sheet of a pixel drawn by its view depth and laid over the kept frame, its reflections '
                       'traced on the glass alone. '
                       'Built by srp-026g/shaders/glass_layer_pack.py. '
                       f'SHA-256 of all {len(outputs)} resources in path order ' + sha(b''.join(outputs.values())),
        'base_db_sha256': STOCK_DB, 'requires': LAYERS, 'operations': operations,
    }
    for path, data in outputs.items():
        target = args.out / 'files' / path
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_bytes(data)
    manifest = args.out / 'pack.json'
    manifest.write_text(json.dumps(pack, indent=2) + '\n')
    print(f'{manifest}: {sha(manifest.read_bytes())}')


if __name__ == '__main__':
    main()
