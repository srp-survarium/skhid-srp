#!/usr/bin/env python3
"""Give the ambient light's programs the occlusion of each side of a two-sided surface, and the colour of what the faces
around it give back (patch 446, docs/notes/baked-ao.md).

    two_sides.py <game folder> <new folder> [--listings N]

The game lights a surface by its probe with `diffuse(n) + diffuse(-n) * translucency` (0x180980): the light of the side
seen and, through a leaf, that of the other. One value of the occlusion target then multiplies the sum. On a baked map
that value is the more open side's (baked_ao_resolve.ps), and a second target of the patch, at slot 51, has how much less
than it each side gets: 1 - share in x for the side seen, in y for the other. 0 where nothing is bound there, and on any
surface with one side: both take the target's value, as the game draws them.

A third target of the patch, at slot 52, has the tint of the light each side gets, for a brightness of 1: 1 - red and 1 -
blue, in xy for the side seen and in zw for the other; green is what is left of the brightness. 0 is white.

What changes, in every program a game folder mounts (whichever pack made it):

  environment_probe_lighting,        the light of the side seen times its share, that through the surface times the
  environment_probe_tier(_falloff)_light   other's; the reflection times the share of the side seen; with affect_diffuse 0
                                     the whole diffuse output times the share of the side seen. The light through the
                                     surface also times the other side's tint over that of the side seen
  ambient_light, the added ones      the light times the share of the side seen (the multiplied ones scale what is there)
  apply_ssao_and_hba                 what it multiplies all of the ambient light by, the occlusion target, times the tint
                                     of the side seen

Vostok 0.11e's programs light the side seen alone: on its weathers the target holds that side's value.

The buffer of names a program carries (its reflection) stays as it is, so the engine binds nothing at the slots. Each
program is edited by what its instructions read, and refused if they are not of the forms below; then each result is read
by fxc (--listings of them, all by default). One refused, or a count that is not COUNTS', and nothing is written.
"""
import argparse
import collections
import os
from pathlib import Path
import subprocess
import sys
import tempfile
from typing import NamedTuple

from post_blend_pack import HERE, dxbc_at
from recover import Dxbc, Fxc

sys.path.insert(0, str(HERE.parent / 'scripts/weapon-decal-uv'))
from shaders import INPUT, OUTPUT, Program, dest, ins, scalar, string, swizzled, uint, vector  # noqa: E402
sys.path.insert(0, str(HERE.parents[1] / 'tools'))
from testpatch import game_data_bin, layers  # noqa: E402

SIDES, TINTS = 51, 52
# Green of a tint, by the shares of brightness of the three (ao-bake's paint.rs): 1 + these of the target's two.
GREEN = 0.2126 / 0.7152, 0.0722 / 0.7152
COUNTS = {'environment_probe_lighting.ps': 32, 'environment_probe_tier_light.ps': 8,
          'environment_probe_tier_falloff_light.ps': 8, 'ambient_light.ps': 12, 'apply_ssao_and_hba.ps': 2}
ADDED = 34  # where an ambient light's permutation name has CONFIG_VERTEX_BLENDED_TECHNIQUE: 1, the added ones
ADD, DIV, FTOI, LD, MAD, MOV, MUL, SAMPLE, SAMPLE_L, TEXTURE_2D = 0, 14, 27, 45, 50, 54, 56, 69, 72, 88 | 3 << 11
WHOLE = {15, 16, 17, LD, SAMPLE, SAMPLE_L}  # with dp2, dp3 and dp4
FLOW = {18, 21, 31, 62}  # else, endif, if, ret
LANES = {ADD, DIV, MAD, MUL}  # what works component by component
TEMP, IMMEDIATE, TEXTURE = 0, 4, 7
POSITION = 1  # D3D_NAME_POSITION
XYZ = 7


class Operand(NamedTuple):
    words: list
    kind: int
    register: int
    mode: int  # 0 a mask, 1 a swizzle, 2 one component
    chosen: int
    indices: tuple = ()  # the temporaries that say which register

    @property
    def components(self):
        """The components a source gives, in order."""
        if self.mode == 1:
            return [self.chosen >> 2 * i & 3 for i in range(4)]
        return [self.chosen & 3] * 4


def operand(op, at):
    """The operand at `at` of an instruction, and where the next begins."""
    token, start = op[at], at
    at += 1 + (token >> 31)
    kind = token >> 12 & 255
    if kind == IMMEDIATE:
        at += 4 if token & 3 == 2 else 1
        return Operand(op[start:at], kind, -1, 0, 0), at
    register, indices = -1, []
    for dimension in range(token >> 20 & 3):
        form = token >> 22 + 3 * dimension & 7
        if form not in (0, 2, 3):
            raise ValueError('a register of 64 bits')
        if form != 2:
            register = op[at] if dimension == 0 else register
            at += 1
        if form:
            index, at = operand(op, at)
            indices.append(index)
    return Operand(op[start:at], kind, register, token >> 2 & 3, token >> 4 & 255, tuple(indices)), at


def operands(op):
    """An instruction's operands: the first is what it writes."""
    out, at = [], 1
    if op[0] >> 31:
        raise ValueError('an extended instruction')
    while at < len(op):
        one, at = operand(op, at)
        out.append(one)
    return out


def opcode(op):
    return op[0] & 2047


def slots(p):
    """The slot of each texture the reflection names."""
    data = p.chunks[b'RDEF']
    count, at = uint(data, 8), uint(data, 12)
    rows = [(string(data, uint(data, at + 32 * i)), uint(data, at + 32 * i + 4), uint(data, at + 32 * i + 20)) for i in range(count)]
    return {name: slot for name, sort, slot in rows if sort == 2}


def reads(op, register, *components):
    """Which sources of an instruction read one of `components` of temporary `register`."""
    to, *sources = operands(op)
    # What multiplies component by component reads those of its swizzle that it writes; what sums or samples, any.
    used = range(4) if opcode(op) in WHOLE or to.mode else [i for i in range(4) if to.chosen >> i & 1]
    if any(index.kind == TEMP and index.register == register for one in (to, *sources) for index in one.indices):
        raise ValueError('a register named by one that is followed')
    return [n for n, source in enumerate(sources) if source.kind == TEMP and source.register == register
            and {source.components[i] for i in used} & set(components)]


def one_less(register):
    """The source 1 - x of all of a temporary, as the two operands of an add: the negation is an extended token."""
    return [swizzled(0, 'xyzw')[0] | 1 << 31, 0x41, register], vector(1, 1, 1, 1)


class Edit:
    """A program being edited: `k` is the temporary with the two shares, `tint` that with what is asked of the tints."""

    def __init__(self, dx):
        self.p = Program(bytes(4) + dx)
        self.textures = slots(self.p)
        if any(opcode(op) == 88 and op[2] in (SIDES, TINTS) for op in self.p.ops):
            raise ValueError('occupied texture slot')
        self.k, self.t, self.tint = self.p.temp(), self.p.temp(), self.p.temp()
        signature = self.p.chunks[b'ISGN']
        positions = [uint(signature, 8 + 24 * i + 16) for i in range(uint(signature, 0)) if uint(signature, 8 + 24 * i + 8) == POSITION]
        if len(positions) != 1:
            raise ValueError('no position')
        self.position = positions[0]

    def one(self, found, what):
        if len(found) != 1:
            raise ValueError(f'{len(found)} of {what}')
        return found[0]

    def sampled(self, name):
        """Where the texture `name` is sampled, and into which temporary, whole."""
        slot = self.textures[name]
        at = self.one([i for i, op in enumerate(self.p.ops) if opcode(op) in (SAMPLE, SAMPLE_L)
                       and any(o.kind == TEXTURE and o.register == slot for o in operands(op))], f'samples of {name}')
        to, texture = operands(self.p.ops[at])[0:3:2]
        if to.kind != TEMP or to.chosen & 15 != 15 or texture.components != [0, 1, 2, 3]:
            raise ValueError(f'{name} is not sampled whole')
        return at, to.register

    def scaled(self, value, to):
        """A temporary: `value` by the share of the side seen, in the components `to` takes of it; and a source of it."""
        return (ins(MUL, dest(self.t, to.chosen & 15), value.words, swizzled(self.k, 'xxxx')),
                Operand(swizzled(self.t, 'xyzw'), TEMP, self.t, 1, 0xe4))

    def reflection(self):
        at, value = self.sampled('t_ssao_accumulator')
        self.p.ops.insert(at + 1, ins(MUL, dest(value, 1), scalar(value, 0), scalar(self.k, 0)))

    def channels(self, before, light):
        """Which of red, green and blue each component of the source `light` of instruction `before` is: a probe's light,
        sampled whole, and between the two only steps that keep each in its component."""
        sampled = self.textures['t_probe_cubemap_diffuse']
        for op in reversed(self.p.ops[:before]):
            if opcode(op) in FLOW or opcode(op) >= 88:
                continue
            to, *sources = operands(op)
            if to.kind != TEMP or to.register != light.register or not to.chosen & XYZ:
                continue
            if opcode(op) in (SAMPLE, SAMPLE_L):
                if sources[1].register != sampled or sources[1].components != [0, 1, 2, 3]:
                    break
                return light.components
            written = [i for i in range(3) if to.chosen >> i & 1]
            read = [[one.components[i] for i in written] for one in sources if one.kind != IMMEDIATE]
            if opcode(op) not in LANES or any(one != written and len(set(one)) > 1 for one in read):
                break
        raise ValueError('the light through the surface does not keep its colours in place')

    def lit_through(self):
        """`front + back * translucency`: each by its side's share, and the back's by the ratio of the tints."""
        ops = self.p.ops
        at, parameters = self.sampled('t_parameters')
        found = []
        for i in range(at + 1, len(ops)):
            if opcode(ops[i]) in FLOW:
                continue
            if reads(ops[i], parameters, 2):
                found.append(i)
            to = operands(ops[i])[0]
            if to.kind == TEMP and to.register == parameters and to.chosen & 4:
                break
        i = self.one(found, 'reads of the translucency')
        to, *sources = operands(ops[i])
        which = self.one(reads(ops[i], parameters, 2), 'translucencies')
        if set(sources[which].components[:3]) != {2} or sources[which].words[0] >> 31:
            raise ValueError('the translucency is not read alone')
        if opcode(ops[i]) not in (MUL, MAD) or which == 2:
            raise ValueError('the translucency is neither multiplied nor added by')
        channels = self.channels(i, sources[1 - which])
        self.through = self.p.temp()
        share = [ins(MUL, dest(self.k, 2), scalar(self.k, 1), scalar(parameters, 2)),
                 ins(MUL, dest(self.through, to.chosen & 15), swizzled(self.tint, ''.join('xyzz'[one] for one in channels)),
                     swizzled(self.k, 'yyyy'))]
        sources[which] = Operand(swizzled(self.through, 'xyzw'), TEMP, self.through, 1, 0xe4)
        if opcode(ops[i]) == MAD:
            before, sources[2] = self.scaled(sources[2], to)
            ops[i:i+1] = [*share, before, ins(MAD, to.words, *(source.words for source in sources))]
            return
        if to.kind != TEMP:
            raise ValueError('the light through the surface is not added to that of the side seen')
        ops[i:i+1] = [*share, ins(MUL, to.words, *(source.words for source in sources))]
        back = to.register
        for j in range(i + 3, len(ops)):
            if opcode(ops[j]) in FLOW:
                break
            to, *sources = operands(ops[j])
            reading = reads(ops[j], back, 0, 1, 2)
            if not reading:
                if to.kind == TEMP and to.register == back:
                    break
                continue
            if opcode(ops[j]) == MUL and to.kind == TEMP and to.register == back and len(reading) == 1:
                continue
            if opcode(ops[j]) == MAD and reading == [2] and not sources[2].words[0] >> 31:
                front = self.one([n for n in (0, 1) if sources[n].kind == TEMP], 'lights of the side seen')
                before, sources[front] = self.scaled(sources[front], to)
                ops[j:j+1] = [before, ins(MAD, to.words, *(source.words for source in sources))]
                return
            break
        raise ValueError('the light through the surface is not added to that of the side seen')

    def output(self, by):
        """The whole of what the program gives its first target, by the source `by`."""
        found = []
        for i, op in enumerate(self.p.ops):
            if opcode(op) not in FLOW and opcode(op) < 88 and opcode(op) != 53:
                to = operands(op)[0]
                if to.kind == OUTPUT and to.register == 0 and to.chosen & XYZ:
                    if to.chosen & 15 != XYZ or op[0] >> 13 & 1:
                        raise ValueError('the diffuse output is not written as one')
                    found.append(i)
        if not found:
            raise ValueError('no diffuse output')
        for i in reversed(found):
            op = self.p.ops[i]
            length = len(operands(op)[0].words)
            self.p.ops[i:i+1] = [[op[0], *dest(self.t, XYZ), *op[1 + length:]],
                                 ins(MUL, dest(0, XYZ, OUTPUT), swizzled(self.t, 'xyzx'), by)]

    def tinted(self):
        """What the pass multiplies the ambient light by, times the tint of the side seen."""
        at, _ = self.sampled('t_ssao_accumulator')
        _, where, _, sampler, level = operands(self.p.ops[at])
        # The tint in xyz: red and blue are 1 - what is held, and green is exactly 1 where nothing is.
        self.p.ops[at:at] = [
            ins(SAMPLE_L, dest(self.k, 15), where.words, swizzled(TINTS, 'xyzw', TEXTURE), sampler.words, level.words),
            *self.greens(self.k, 'xxxx', 'yyyy', 2),
            ins(ADD, dest(self.k, 15), *one_less(self.k)),
            ins(MOV, dest(self.tint, 5), swizzled(self.k, 'xxyx')),
        ]
        self.output(swizzled(self.tint, 'xyzx'))
        return self.finished(TINTS)

    def greens(self, held, reds, blues, mask):
        """Greens of what the temporary `held` has of red and blue, into components of `tint`."""
        return [ins(MUL, dest(self.tint, mask), swizzled(held, reds), vector(*[GREEN[0]] * 4)),
                ins(MAD, dest(self.tint, mask), swizzled(held, blues), vector(*[GREEN[1]] * 4), swizzled(self.tint, 'xyzw')),
                ins(ADD, dest(self.tint, mask), swizzled(self.tint, 'xyzw'), vector(1, 1, 1, 1))]

    def shares(self, tints):
        """The start: `k` gets the shares of the two sides, and with `tints` `tint` the other side's over the seen one's."""
        pixel = [ins(FTOI, dest(self.k, 3), swizzled(self.position, 'xyxx', INPUT)), ins(MOV, dest(self.k, 12), vector(0, 0, 0, 0))]
        ratio = [
            ins(LD, dest(self.t, 15), swizzled(self.k, 'xyzw'), swizzled(TINTS, 'xyzw', TEXTURE)),
            *self.greens(self.t, 'xzxz', 'ywyw', 3),
            ins(DIV, dest(self.tint, 2), scalar(self.tint, 1), scalar(self.tint, 0)),
            ins(ADD, dest(self.t, 15), *one_less(self.t)),
            ins(DIV, dest(self.tint, 5), swizzled(self.t, 'zzwz'), swizzled(self.t, 'xxyx')),
        ] if tints else []
        first = next(i for i, op in enumerate(self.p.ops) if opcode(op) == 104) + 1
        self.p.ops[first:first] = [
            *pixel, *ratio,
            ins(LD, dest(self.k, 15), swizzled(self.k, 'xyzw'), swizzled(SIDES, 'xyzw', TEXTURE)),
            ins(ADD, dest(self.k, 15), *one_less(self.k)),
        ]
        return self.finished(SIDES, *[TINTS] * tints)

    def finished(self, *slots):
        ops = self.p.ops
        last = max(i for i, op in enumerate(ops) if opcode(op) == 88) + 1
        ops[last:last] = [ins(TEXTURE_2D, [0x107000, slot], [0x5555]) for slot in slots]
        self.p.original_ops += len(slots)  # STAT's instruction count excludes declarations
        return self.p.finish()[4:]


def two_sides(family, dx):
    edit = Edit(dx)
    if family == 'apply_ssao_and_hba.ps':
        return edit.tinted()
    through = 't_probe_cubemap_diffuse' in edit.textures and 't_diffuse' not in edit.textures
    if family != 'ambient_light.ps':
        edit.reflection()
    if through:
        edit.lit_through()
    else:
        edit.output(swizzled(edit.k, 'xxxx'))
    return edit.shares(through)


def wanted(path):
    family, permutation = path.split('/')[2:4]
    return family in COUNTS and (family != 'ambient_light.ps' or permutation[ADDED] == '1')


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('game', type=Path)
    parser.add_argument('out', type=Path)
    parser.add_argument('--listings', type=int, default=sum(COUNTS.values()))
    args = parser.parse_args()
    if args.out.exists():
        parser.error(f'{args.out} already exists')
    tool, (mounted, _) = game_data_bin(), layers(args.game)
    names = subprocess.run([tool, 'files', *mounted], check=True, capture_output=True, text=True).stdout.splitlines()
    paths = sorted(name.split('\t')[0] for name in names if name.startswith('shaders/sm_4_0/'))
    paths = [path for path in paths if path.count('/') == 3 and wanted(path)]
    found = collections.Counter(path.split('/')[2] for path in paths)
    if found != COUNTS:
        parser.error(f'the game mounts {dict(found)}, not {COUNTS}')
    outputs, refused = {}, []
    with tempfile.TemporaryDirectory(dir=args.out.parent) as work:
        (Path(work) / 'paths').write_text('\n'.join(paths) + '\n')
        subprocess.run([tool, 'get', *mounted, '--out', Path(work) / 'files', '--paths', Path(work) / 'paths'],
                       check=True, stdout=subprocess.DEVNULL)
        for path in paths:
            base = (Path(work) / 'files' / path).read_bytes()
            at = dxbc_at(base)
            try:
                outputs[path] = base[:at] + two_sides(path.split('/')[2], base[at:])
            except ValueError as error:
                refused.append(f'{path}: {error}')
    fxc = Fxc(3) if args.listings else None
    for path in list(outputs)[:args.listings]:
        try:
            listing = fxc.disassembly(Dxbc(outputs[path][dxbc_at(outputs[path]):]))
        except (RuntimeError, OSError) as error:
            refused.append(f'{path}: fxc: {error}')
            continue
        if os.environ.get('TWO_SIDES_LISTINGS'):
            print('\n'.join([f'== {path}', *(line for line in listing if not line.startswith('//'))]))
    if refused:
        parser.error(f'{len(refused)} programs refused, nothing written:\n' + '\n'.join(refused))
    for path, data in outputs.items():
        target = args.out / path
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_bytes(data)
    print(f'{len(outputs)} programs, 0 refused')


if __name__ == '__main__':
    main()
