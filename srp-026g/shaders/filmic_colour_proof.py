#!/usr/bin/env python3
"""Show what the Filmic tone curve does to colour, against the map's own curve.

    filmic_colour_proof.py <content packs directory> <filmic-meter pack folder>

Runs the packs' own post blend programs, instruction by instruction, on a grid of colours, light and
exposures: Classic (the listed post-blend), Filmic as filmic-meter@1 had it, and the given pack's. The grading
table is one that changes nothing; bloom, god rays, grain and vignette are off, and so is the dark
desaturation after the curve, which is the same in all three.

Prints by level of brightness (0 to 255 on the screen) the colour strength (Oklab chroma) over Classic's
at the same brightness, the hue's angle from Classic's, and the brightness of the same light. The turn is the
light at which Classic's gain on a channel is the highest: up to it Classic strengthens colour, past it Classic
washes it out. Fails if
  * a colour whose channels are all short of the turn is not Classic's within 1 % and half a degree;
  * a colour whose channels are all past it is not filmic-meter@1's;
  * between the two a nearly pure colour is over 7 % stronger than in both;
  * a grey's brightness is not filmic-meter@1's;
  * a channel or the brightness falls while the light grows, or bends more sharply than Classic's or @1's.

A 0.11 weather is drawn by the listed v011e-radar-fog under either choice (`tools/check filmic-meter-draw`
shows the exe picks it). Fails if that program does not draw the curve of the weather's own numbers on each
channel, or the pack has a blend for these weathers. Prints how far the meter, all that Filmic changes
there, can move the brightness and the colour: it is held within half a stop of Classic's.
"""
import json
from pathlib import Path
import struct
import sys

import numpy as np

import light_skip_proof as sm4

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / 'scripts/weapon-decal-uv'))
from shaders import Program, string, uint  # noqa: E402

sm4.NAMES[69] = 'sample'
FAMILIES = 'files/shaders/sm_4_0/'
PLAIN = '_' * 67
LEVELS = [15, 25, 50, 75, 100, 125, 150, 175, 200, 225]
SRGB = {   # as they are named on a picture; the light is their linear value times the sweep
    'warm wall': (1, .8, .6), 'warm lamp': (1, .7, .35), 'grass': (.55, .7, .35), 'green lamp': (.5, 1, .55),
    'blue sky': (.6, .8, 1), 'blue lamp': (.35, .6, 1),
}
LIGHT = np.exp(np.arange(np.log(1e-5), np.log(3e3), .01))
WEIGHTS = np.array([.2125, .7154, .0721])
OPERATIONS = {
    'add': np.add, 'mul': np.multiply, 'div': np.divide, 'min': np.fmin, 'max': np.fmax, 'exp': np.exp2, 'log': np.log2,
    'sqrt': np.sqrt, 'rsq': lambda a: 1 / np.sqrt(a), 'mad': lambda a, b, c: a * b + c, 'mov': lambda a: a,
}
TESTS = {'eq': np.equal, 'ne': np.not_equal, 'lt': np.less, 'ge': np.greater_equal}
BITS = {'and': np.bitwise_and, 'or': np.bitwise_or}


class Blend:
    """A post blend program, run on many pixels at once. A register component holds 32-bit words, as the card's."""

    def __init__(self, path):
        data = path.read_bytes()
        self.code = sm4.decode(sm4.shdr(data))
        rdef = Program(data).chunks[b'RDEF']
        self.where, self.textures, slots = {}, {}, {}
        for i in range(uint(rdef, 8)):
            at = uint(rdef, 12) + 32 * i
            (self.textures if uint(rdef, at + 4) == 2 else slots)[string(rdef, uint(rdef, at))] = uint(rdef, at + 20)
        self.textures = {slot: name for name, slot in self.textures.items()}
        for i in range(uint(rdef, 0)):
            at = uint(rdef, 4) + 24 * i
            for j in range(uint(rdef, at + 4)):
                variable = uint(rdef, at + 8) + 24 * j
                self.where[string(rdef, uint(rdef, variable))] = slots[string(rdef, uint(rdef, at))], uint(rdef, variable + 4)

    def __call__(self, colour, average, **constants):
        """The linear colour the program writes for the frame's `colour` (pixels, 3), constants by name."""
        buffers = {}
        for name, values in constants.items():
            slot, offset = self.where[name]
            for i, value in enumerate(values):
                at = offset // 4 + i
                buffers[slot, at // 4, at % 4] = np.float32(value)
        registers, output, at = {}, {}, 0

        def read(operand, position):
            if operand[0] == sm4.LITERAL:
                return np.uint32(operand[1][position % len(operand[1])])
            kind, index, _, mode, select, modifier = operand
            component = select >> 2 * position & 3 if mode == 1 else select & 3
            if kind == sm4.TEMP:
                word = registers[index[0], component]
            elif kind == sm4.CONSTANTS:
                word = np.float32(buffers.get((*index, component), 0)).view(np.uint32)
            else:   # the only input is the place on the screen: its middle
                word = np.float32(.5).view(np.uint32)
            word = word & 0x7fffffff if modifier & 2 else word
            return word ^ np.uint32(0x80000000) if modifier & 1 else word

        def number(operand, position):
            return read(operand, position).view(np.float32)

        def texel(name, u, v, w, component):
            if name == 't_color_grading_lut':   # sixteen texels a side, each its own colour
                return np.clip((np.float64([u, v, w, 0][component]) - 1 / 32) * 16 / 15, 0, 1)
            return {'t_frame_color': colour[:, component % 3], 't_frame_luminance': average}.get(name, 0)

        def skip(at, ends):
            depth = 0
            while depth or self.code[at][0] not in ends:
                depth += {'if': 1, 'endif': -1}.get(self.code[at][0], 0)
                at += 1
            return at + 1

        while self.code[at][0] != 'ret':
            name, saturated, not_zero, operands = self.code[at]
            at += 1
            if name == 'if':
                taken, = np.unique(read(operands[0], 0) != 0)   # every test is of a constant here
                if taken != bool(not_zero):
                    at = skip(at, ('else', 'endif'))
                continue
            if name in ('else', 'endif'):
                at = skip(at, ('endif',)) if name == 'else' else at
                continue
            kind, index, _, _, mask, _ = operands[0]
            values = {}
            for c in (c for c in range(4) if mask >> c & 1):
                sources = operands[1:]
                if name in OPERATIONS:
                    value = OPERATIONS[name](*(number(o, c) for o in sources))
                elif name in TESTS:
                    value = np.where(TESTS[name](*(number(o, c) for o in sources)), np.uint32(0xffffffff), np.uint32(0))
                elif name in BITS:
                    value = BITS[name](*(read(o, c) for o in sources))
                elif name == 'movc':
                    value = np.where(read(sources[0], c) != 0, read(sources[1], c), read(sources[2], c))
                elif name in sm4.DOTS:
                    value = sum(number(sources[0], p) * number(sources[1], p) for p in range(sm4.DOTS[name]))
                else:   # sample and sample_l
                    texture = self.textures[sources[1][1][0]]
                    uvw = [number(sources[0], p) for p in range(3 if texture == 't_color_grading_lut' else 2)]
                    value = texel(texture, *(uvw + [0])[:3], sources[1][4] >> 2 * c & 3)
                value = np.asarray(value)
                if value.dtype != np.uint32:
                    value = np.float32(np.fmax(0, np.fmin(1, value)) if saturated else value).view(np.uint32)
                values[c] = value
            for c, value in values.items():
                (registers if kind == sm4.TEMP else output)[index[0], c] = value
        return np.stack([np.broadcast_to(output[0, c].view(np.float32), len(colour)) for c in range(3)], 1).astype(float)


def linear(srgb):
    srgb = np.asarray(srgb, float)
    return np.where(srgb <= .04045, srgb / 12.92, ((srgb + .055) / 1.055) ** 2.4)


def screen(value):
    """0.26g's gamma copy."""
    return 255 * np.where(value <= .0031308, 12.92 * value, 1.055 * np.clip(value, 1e-9, None) ** (1 / 2.4) - .055)


def screen_v011(value):
    """0.11e's, which its weathers draw."""
    return 255 * np.clip(value, 0, None) ** (1 / 2.2)


def oklab(rgb):
    lms = np.cbrt(np.clip(rgb, 0, None) @ np.array([[.4122214708, .2119034982, .0883024619],
                                                   [.5363325363, .6806995451, .2817188376],
                                                   [.0514459929, .1073969566, .6299787005]]))
    return lms @ np.array([[.2104542553, 1.9779984951, .0259040371], [.7936177850, -2.4285922050, .4072426305],
                           [-.0040720468, .4505937099, -.4328467890]])


class Sweep:
    """What a program draws of one colour as its light grows: level, strength and hue of the colour."""

    def __init__(self, colour, rgb, copy):
        self.colour, self.rgb = colour, rgb
        self.channels, self.level = copy(rgb), copy(rgb @ WEIGHTS)
        _, a, b = oklab(rgb).T
        self.strength, self.hue = np.hypot(a, b), np.unwrap(np.arctan2(b, a))

    def against(self, classic, level):
        """(strength over Classic's, degrees from Classic's hue) at a level both reach; else None."""
        if level > min(self.level.max(), classic.level.max()):
            return None
        at = [[np.interp(level, s.level, v) for v in (s.strength, s.hue)] for s in (self, classic)]
        return at[0][0] / at[1][0], (np.degrees(at[0][1] - at[1][1]) + 180) % 360 - 180

    def falls(self):
        """The most a channel or the brightness goes back, in levels."""
        return max(0, -min(np.diff(self.channels, axis=0).min(), np.diff(self.level).min()))

    def bend(self):
        """The most a channel's rise changes from one hundredth more light to the next, in levels."""
        return np.abs(np.diff(self.channels, 2, axis=0)).max()


def wheel():
    """Sixteen hues, from pale to nearly pure."""
    for turn in np.arange(16) / 16 * 2 * np.pi:
        pure = .5 + .5 * np.cos(turn - np.array([0, 2, 4]) * np.pi / 3)
        for grey in (.8, .5, .2, .02):
            yield grey + (1 - grey) * pure


def draw(blend, copy, average, colours, **constants):
    colours = [np.asarray(c, float) / (np.asarray(c, float) @ WEIGHTS) for c in colours]
    pixels = np.concatenate([LIGHT[:, None] * c for c in colours]).astype(np.float32)
    drawn = np.split(blend(pixels, average, **constants), len(colours))
    return [Sweep(colour, rgb, copy) for colour, rgb in zip(colours, drawn, strict=True)]


def table(title, names, classic, old, new):
    print(f'\n{title}\n{"level":>25}' + ''.join(f'{level:7}' for level in LEVELS))
    for name, *sweeps in zip(names, classic, old, new, strict=True):
        reference = sweeps.pop(0)
        for what, column, form in (('strength', 0, '{:7.2f}'), ('hue', 1, '{:+7.1f}')):
            for which, sweep in zip(('@1', 'new'), sweeps, strict=True):
                row = [sweep.against(reference, level) for level in LEVELS]
                print(f'{name:>11} {what:>8} {which:>4}' + ''.join('      -' if r is None else form.format(r[column]) for r in row))
    print(f'{"grey: level of the same light":>25}' + ''.join(
        f'{np.interp(level, classic[-1].level, new[-1].level):7.0f}' for level in LEVELS))


def judge(title, classic, old, new):
    """The wheel's worst numbers, and whether they are as the notes at the top say. The wheel ends with a grey."""
    seen = classic[-1].level > 8   # nearer black the program's 1 - exp(-u) is rounding
    turn = np.argmax(np.where(seen, classic[-1].rgb[:, 1] / LIGHT, 0))
    off, turned, far, over = 0, 0, 0, 0
    for c, o, n in zip(classic, old, new, strict=True):
        short, past = (np.searchsorted(LIGHT, LIGHT[turn] / v) for v in (c.colour.max(), c.colour.min()))
        for level in range(8, 250, 2):
            at, before = n.against(c, level), o.against(c, level)
            if at is None or before is None:
                break
            if level <= min(c.level[short - 1], n.level[short - 1]):
                off, turned = max(off, abs(at[0] - 1)), max(turned, abs(at[1]))
            over = max(over, at[0] / max(1, before[0]) - 1)
        far = max(far, np.abs(n.channels - o.channels)[past + 1:].max(initial=0))
    darker = max(np.abs(n.level - o.level).max() for o, n in zip(old, new, strict=True))
    grey = np.abs(new[-1].level - old[-1].level).max()
    falls, bends = max(n.falls() for n in new), [max(s.bend() for s in sweeps) for sweeps in (classic, old, new)]
    print(f'{title:<37} turn at level {classic[-1].level[turn]:.0f}; short of it {100 * off:.1f} % and {turned:.1f} deg from '
          f'Classic; past it {far:.2f} levels from @1; between {100 * over:.1f} % over both; brightness {darker:.1f} from @1 '
          f'(grey {grey:.2f}); falls {falls:.3f}; bends {bends[2]:.2f} (Classic {bends[0]:.2f}, @1 {bends[1]:.2f})')
    return off < .01 and turned < .5 and far < .1 and over < .07 and grey < .1 and falls < .02 and bends[2] < 1.2 * max(bends[:2])


def weather(title, blend, value, ring):
    """Whether the program draws the curve of the weather's numbers; and what the meter's half stop moves."""
    a, b, c, d, e, f, white = (value[k] for k in ('shoulder_strength', 'linear_strength', 'linear_angle', 'toe_strength',
                                                  'toe_numerator', 'toe_denominator', 'linear_white'))
    constants = {'filmic_tonemap_packed_parameters_0': (a, b, c, d), 'filmic_tonemap_packed_parameters_1': (e, f, white, 1e9)}
    off, moved, strength = 0, 0, 0
    for average in (.05, .09, .15, .25, .4, 1):
        drawn = draw(blend, screen_v011, average, ring, **constants)
        seen = np.clip(average, .09, .4)
        exposure = ((1.03 - .1 / (np.log10(seen + 1) + 2)) / seen) ** .2
        for sweep in drawn:
            x = np.maximum(a * .01, LIGHT[:, None] * sweep.colour * exposure)
            curve = np.clip(x * (b * x + c) / (x * (d * x + e) + f), 0, 1)
            off = max(off, np.abs(sweep.channels - 255 * curve).max())
        for stop in (-.5, .5):
            for sweep, other in zip(drawn, draw(blend, screen_v011, average * 2 ** stop, ring, **constants), strict=True):
                moved = max(moved, np.abs(other.level - sweep.level).max())
                strength = max([strength, *(abs(other.against(sweep, level)[0] - 1) for level in range(8, 200, 4)
                                            if other.against(sweep, level))])
    print(f'{title:<30} at most {off:.2f} levels from the curve of its own numbers; the meter moves it {moved:.0f} levels at '
          f'most, the colour strength at a level by {100 * strength:.1f} %')
    return off < .1


def main():
    packs, pack = map(Path, sys.argv[1:3])
    listed = [row.split('\t')[1] for row in (HERE.parents[1] / 'release/content.tsv').read_text().splitlines()
              if row.startswith(('pack\tpost-blend@', 'pack\tv011e-radar-fog@'))]
    blends, weathers = (packs / name.replace('@', '-') / FAMILIES for name in sorted(listed))
    names, good = [*SRGB, 'grey'], True
    colours, ring = [*map(linear, SRGB.values()), (1, 1, 1)], [*wheel(), (1, 1, 1)]

    def three(classic, family, key):
        return [Blend(classic / key), *(Blend(folder / FAMILIES / f'{family}.ps' / key)
                                        for folder in (packs / 'filmic-meter-1', pack))]

    # The maps' exposure profiles (atmosphere_parameters3.w; 0 has none) at an average light: all of them, and a
    # map without one in the dark, at middle and at bright light; then the other qualities' programs.
    markers = [(0, .15), (0, .02), (0, 1), (-32281, .15), (32909, .15), *((m, .05) for m in (33001, 33002, 33003, 33008, 33021, 33100))]
    for quality, marker, average in [*((2, *m) for m in markers), (0, 0, .15), (0, 33001, .05), (1, 0, .15), (3, 0, .15)]:
        programs = three(blends / 'complex_post_process_blend.ps', 'filmic_blend', f'__{quality}{"_" * 20}00{"_" * 42}')
        constants = {'atmosphere_parameters3': (0, 0, 0, marker), 'blueshift': (1e9,)}
        if (quality, marker, average) == (2, 0, .15):
            table('Maps with the game\'s own curve', names, *(draw(p, screen, average, colours, **constants) for p in programs))
            print()
        good &= judge(f'quality {quality}, profile {marker}, light {average}',
                      *(draw(p, screen, average, ring, **constants) for p in programs))

    others = {path.name for path in (pack / FAMILIES).iterdir()} - {'filmic_blend.ps', 'filmic_histogram.ps'}
    print(f'\nPrograms for the 0.11 weathers in {pack.name}: {", ".join(sorted(others)) or "none"}')
    good &= not others
    blend = Blend(weathers / 'complex_post_process_blend_v011w_026g.ps' / PLAIN)
    for edit in ('v011w-renderer-1', 'v011w-chemical-day-1'):
        edits = json.loads((HERE.parent / f'scripts/content-edit/{edit}.json').read_text())['add_value']
        for files, value in ((e['files'], e['value']) for e in edits if e['key'] == 'srp_renderer_v011w'):
            good &= weather(files[0].split('/')[1], blend, value, ring)
    if not good:
        sys.exit('FAIL: a line above is over a limit named at the top of this script')


if __name__ == '__main__':
    with np.errstate(all='ignore'):
        main()
