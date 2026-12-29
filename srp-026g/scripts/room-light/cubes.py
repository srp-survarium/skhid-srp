"""A probe's cube files (DXT5, six faces), and the light the game takes from them.

A texel holds light as c / a: 0.26g's programs take (c / a)^2 / 4, 0.11e's (c / a)^2.2. Its colour has 31 and 63
steps, so a dark room's cube has two to six of them and its hue is chance. The alpha has 256 steps and nearly every
file leaves it at 1: with a colour a step or two higher over an alpha below 1 a block says the same light finely.
"""
import struct

import numpy as np

STEPS = np.array([31, 63, 31])
HEADER = 128
AXES = np.array([[1, 0, 0], [-1, 0, 0], [0, 1, 0], [0, -1, 0], [0, 0, 1], [0, 0, -1]], float)
# environment_probe.h of the v0.11 weathers: its eight looks into the coarsest level.
LOOKS = np.array([[0.068099, -0.029749], [-0.333219, -0.031481], [0.484993, -0.106742], [0.140918, 0.672336],
                  [0.005538, -0.785597], [-0.633421, 0.527250], [-0.744960, -0.458875], [0.870996, 0.392627]])


def colours(high, low):
    """A block's four colours (last axis but one) from its two, as steps."""
    return np.stack([high, low, (2 * high + low) / 3, (high + 2 * low) / 3], -2)


def alphas(high, low):
    """A block's eight alphas from its two bytes."""
    if high > low:
        between = [((8 - i) * high + (i - 1) * low) / 7 for i in range(2, 8)]
    else:
        between = [((6 - i) * high + (i - 1) * low) / 5 for i in range(2, 6)] + [0, 255]
    return np.array([high, low] + between) / 255


def read_block(data):
    """Its sixteen texels, rgba."""
    bits = int.from_bytes(data[2:8], 'little')
    alpha = alphas(data[0], data[1])[[bits >> 3 * i & 7 for i in range(16)]]
    high, low, bits = struct.unpack('<HHI', data[8:16])
    ends = [np.array([v >> 11, v >> 5 & 63, v & 31]) for v in (high, low)]
    colour = (colours(*ends) / STEPS)[[bits >> 2 * i & 3 for i in range(16)]]
    return np.concatenate([colour, alpha[:, None]], 1)


class Cube:
    def __init__(self, data):
        self.data = bytearray(data)
        height, self.side, self.count = (struct.unpack_from('<I', data, at)[0] for at in (12, 16, 28))
        assert data[:4] == b'DDS ' and data[84:88] == b'DXT5' and height == self.side, 'not a DXT5 cube'
        self.stride = sum(self.size(level) for level in range(self.count))
        # One byte after the texels: the game's sRGB mark.
        assert len(data) - HEADER - 6 * self.stride in (0, 1), 'not six faces'

    def across(self, level):
        """A level's width in blocks."""
        return max(1, (self.side >> level) + 3 >> 2)

    def size(self, level):
        return 16 * self.across(level) ** 2

    def offset(self, face, level):
        return HEADER + face * self.stride + sum(self.size(at) for at in range(level))

    def level(self, level):
        """(6, side, side, rgba)"""
        n, side, faces = self.across(level), max(1, self.side >> level), []
        for face in range(6):
            at = self.offset(face, level)
            texels = np.array([read_block(self.data[at + 16 * i:at + 16 * i + 16]) for i in range(n * n)])
            faces.append(texels.reshape(n, n, 4, 4, 4).swapaxes(1, 2).reshape(4 * n, 4 * n, 4)[:side, :side])
        return np.array(faces)

    def write(self, level, values):
        """Stores c / a of a level, (6, side, side, rgb)."""
        n, side = self.across(level), max(1, self.side >> level)
        for face in range(6):
            wide = np.pad(values[face], ((0, 4 * n - side),) * 2 + ((0, 0),), 'edge')
            for i in range(n * n):
                y, x = 4 * (i // n), 4 * (i % n)
                at = self.offset(face, level) + 16 * i
                self.data[at:at + 16] = block(wide[y:y + 4, x:x + 4].reshape(16, 3))


def block(texels):
    """The DXT5 block whose c / a comes nearest to these sixteen, each by its own size."""
    texels = np.maximum(texels, 1e-4)
    # The same bytes for the same texels.
    chance = np.random.default_rng(1)
    mean = texels.mean(0) * STEPS
    away = texels * STEPS - mean
    along = np.linalg.svd(away, full_matrices=False)[2][0]
    low, high = (away @ along).min(), (away @ along).max()
    best = None
    for part in (1, .93, .86, .8, .72, .65):
        start = np.stack([mean + along * low, mean + along * high]) * part
        ends = np.rint(start + chance.normal(0, .4 * (part < 1), (2, 3))).clip(0, STEPS)
        found = descend(texels, ends, [int(255 * part), int(255 * part) - 1])
        if best is None or found[0] < best[0]:
            best = found
    _, ends, (high, low), picked = best
    colour, alpha = picked // 8, picked % 8
    ends = [int(r) << 11 | int(g) << 5 | int(b) for r, g, b in ends]
    if ends[0] < ends[1]:
        ends, colour = ends[::-1], np.array([1, 0, 3, 2])[colour]
    return (bytes([high, low]) + sum(int(a) << 3 * i for i, a in enumerate(alpha)).to_bytes(6, 'little')
            + struct.pack('<HHI', *ends, sum(int(c) << 2 * i for i, c in enumerate(colour))))


def descend(texels, ends, alpha):
    """From these ends one step at a time to the least error."""
    def error(ends, alpha):
        values = (colours(*ends) / STEPS)[:, None] / alphas(*alpha)[None, :, None]
        off = ((values[None] - texels[:, None, None]) / texels[:, None, None]) ** 2
        # The game mixes neighbours' colours and alphas apart: a block with one alpha is mixed right.
        off = (off.sum(-1) + .02 * (alphas(*alpha) / alphas(*alpha)[0] - 1) ** 2).reshape(16, -1)
        picked = off.argmin(1)
        return off[np.arange(16), picked].sum(), picked

    least, picked = error(ends, alpha)
    for _ in range(40):
        moved = False
        for i in range(8):
            for step in (-1, 1) if i < 6 else (-31, -9, -3, -1, 1, 3, 9, 31):
                other, others = ends.copy(), list(alpha)
                if i < 6:
                    other[i // 3, i % 3] = np.clip(other[i // 3, i % 3] + step, 0, STEPS[i % 3])
                else:
                    others[i - 6] = int(np.clip(others[i - 6] + step, 40, 255))
                    if others[0] <= others[1]:
                        continue
                found, at = error(other, others)
                if found < least - 1e-9:
                    least, ends, alpha, picked, moved = found, other, others, at, True
        if not moved:
            break
    return least, ends, alpha, picked


def halved(values):
    """The next level: the mean of each two by two."""
    n = values.shape[1] // 2
    return values.reshape(6, n, 2, n, 2, -1).mean((2, 4))


def directions(side):
    """Of a level's texels: (6, side, side, xyz), unit."""
    v, u = (np.mgrid[0:side, 0:side] + .5) / side * 2 - 1
    one = np.ones_like(u)
    faces = [(one, -v, -u), (-one, -v, u), (u, one, v), (u, -one, -v), (u, -v, one), (-u, -v, -one)]
    ways = np.stack([np.stack(face, -1) for face in faces])
    return ways / np.linalg.norm(ways, axis=-1, keepdims=True)


def place(ways):
    """The face a direction meets, and where, -1 to 1."""
    axis = np.abs(ways).argmax(-1)
    along = np.take_along_axis(ways, axis[..., None], -1)[..., 0]
    face = 2 * axis + (along < 0)
    x, y, z = np.moveaxis(ways, -1, 0)
    on = [face == i for i in range(6)]
    return face, np.select(on, [-z, z, x, x, x, -x]) / abs(along), np.select(on, [-y, -y, z, -z, -y, -y]) / abs(along)


def look(level, ways):
    """A level's rgba along directions, mixed from four texels, over the faces' edges too."""
    side = level.shape[1]
    wide = np.zeros((6, side + 2, side + 2, 4))
    v, u = (np.mgrid[-1:side + 1, -1:side + 1] + .5) / side * 2 - 1
    one = np.ones_like(u)
    for at, way in enumerate([(one, -v, -u), (-one, -v, u), (u, one, v), (u, -one, -v), (u, -v, one), (-u, -v, -one)]):
        face, x, y = place(np.stack(way, -1))
        column, row = (np.clip(((k + 1) / 2 * side).astype(int), 0, side - 1) for k in (x, y))
        wide[at] = level[face, row, column]
    for y, x in ((0, 0), (0, -1), (-1, 0), (-1, -1)):   # a cube's corner: the three texels that meet there
        beside, under = (1 if x == 0 else -2), (1 if y == 0 else -2)
        wide[:, y, x] = (wide[:, under, x] + wide[:, y, beside] + wide[:, under, beside]) / 3
    face, x, y = place(ways)
    x, y = ((k + 1) / 2 * side + .5 for k in (x, y))
    column, row = np.floor(x).astype(int), np.floor(y).astype(int)
    right, down = np.minimum(column + 1, side + 1), np.minimum(row + 1, side + 1)
    x, y = (x - column)[..., None], (y - row)[..., None]
    return ((wide[face, row, column] * (1 - x) + wide[face, row, right] * x) * (1 - y)
            + (wide[face, down, column] * (1 - x) + wide[face, down, right] * x) * y)


def over(values):
    """With an alpha of 1."""
    return np.concatenate([values, np.ones(values.shape[:-1] + (1,))], -1)


def ratio(texels):
    return texels[..., :3] / np.maximum(texels[..., 3:], 1e-6)


def light_v011(level, normals):
    """The light 0.11e's program gives a surface from a cube's coarsest level."""
    light = 0
    for third, second in LOOKS:
        ways = np.stack([normals @ [1, second, third], normals @ [third, 1, second], normals @ [second, third, 1]], -1)
        light = light + ratio(look(level, ways)) ** 2.2 / len(LOOKS)
    return light


def lattice():
    """The directions fill_environment_probe_face_diffuse.ps looks along."""
    line = np.arange(-10, 11) * .1
    ways = np.stack(np.meshgrid(line, line, line, indexing='ij'), -1).reshape(-1, 3)
    ways = ways[np.abs(ways).max(1) > 1e-9]
    return ways / np.linalg.norm(ways, axis=1, keepdims=True)


def light_026(sharp, side):
    """The light of every side, as fill_environment_probe_face_diffuse.ps makes it of the sharp cube's first level and
    the light programs read it: (6, side, side, rgb)."""
    ways = lattice()
    lights = ratio(look(sharp, ways)) ** 2 / 4
    lean = np.maximum(directions(side).reshape(-1, 3) @ ways.T, 0)
    # The program turns each direction that points away round: with its opposite in the lattice too, each counts twice.
    return (lean @ lights * 2 / 21 ** 3 * 2 * np.pi / 4).reshape(6, side, side, 3)
