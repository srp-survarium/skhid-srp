"""The leaves of a map's plants as a grid: what `foliage_volumes.py` makes `bot-leaves.bin` of. Needs numpy (the other parts of
the script do not).

A plant the map draws hides a man by its leaves, and the leaves are flat cards with a see-through picture: the server cannot
ask them. So they are counted ahead: in each cell of `CELL_M` the area of leaf that is not see-through, by the cell's volume
and halved (a card turned any way shows half of its area on average). That is how much of a line a metre of the cell stops:
through the cells a line crosses, `exp(-sum of density x metres)` of it gets through (`servers/match-server/src/v026g/bots/
leaves.rs`, which asks three lines to a body).

What counts as leaves: the LOD0 surfaces with an alpha test whose material is `flora` or `grass`, or whose picture is a flora
one; of a bush no bullet meets, its wood too, which is in no other mesh. Left out are the trunks of the ported levels, which
stand in the level's own collision (`WOOD`). A hedge that is a wall to a bullet (`flora/vine/bush_*`) counts by `WALL_SHARE`."""
import struct

import numpy as np

CELL_M = 0.5
# Points on the leaves: one for at most this much of a triangle, m2, and at most so many a triangle.
POINT_M2, POINTS = 0.004, 400
# The picture's level a leaf is drawn with at 30 m on a screen 1920 wide at 90 degrees: a pixel is this wide there, m.
PIXEL_M = 0.03
# Where a cell's byte ends: the density a metre that 255 stands for. A byte b is (b / 255)^2 of it, so thin leaves keep their step.
DENSEST = 8.0
# A brick is this many cells a side: the file and the server keep the cells by bricks, each with a bit a cell.
BRICK = 8
# A bush whose collision a bullet meets is a wall where that mesh holds at least this share of its leaves.
WALLED = 0.9
# What the leaves of such a wall count. Its mesh is the cards its leaves are on, and a line the mesh stops is not asked for
# leaves; one that is asked goes by the cards, where fewer leaves stand than in the cell as a whole. Against the leaves drawn
# before a man on 4,638 looks of live matches on the two levels of such hedges: men in the open called hidden 0.8 % with 0,
# 0.9 % with a quarter, 1.5 % with 1; hidden men called seen 2.0, 1.0 and 0.9 %.
WALL_SHARE = 0.25


class Picture:
    """The alpha of a DXT1 or DXT5 `.dds`, level by level (0..1)."""

    def __init__(self, data):
        self.height, self.width = struct.unpack_from('<II', data, 12)
        kind = data[84:88]
        if kind not in (b'DXT1', b'DXT5'):
            raise ValueError(f'a picture of format {kind}: only DXT1 and DXT5 are read')
        self.levels, at = [], 128
        block = 8 if kind == b'DXT1' else 16
        for level in range(max(1, struct.unpack_from('<I', data, 28)[0])):
            w, h = max(1, self.width >> level), max(1, self.height >> level)
            if min(w, h) < 4 and self.levels:
                break
            across, down = (w + 3) // 4, (h + 3) // 4
            raw = np.frombuffer(data, np.uint8, across * down * block, at).reshape(-1, block)
            texels = (dxt1_alpha if kind == b'DXT1' else dxt5_alpha)(raw)
            self.levels.append(texels.reshape(down, across, 4, 4).swapaxes(1, 2).reshape(down * 4, across * 4)[:h, :w])
            at += across * down * block

    def opaque(self, level, u, v, ref):
        """Which of the points (u, v), the picture repeated, are not see-through: the alpha between the four texels round them."""
        a = self.levels[level]
        h, w = a.shape
        x, y = u * w - 0.5, v * h - 0.5
        x0, y0 = np.floor(x).astype(np.int64), np.floor(y).astype(np.int64)
        fx, fy = x - x0, y - y0
        x1, y1, x0, y0 = (x0 + 1) % w, (y0 + 1) % h, x0 % w, y0 % h
        above = a[y0, x0] * (1 - fx) + a[y0, x1] * fx
        below = a[y1, x0] * (1 - fx) + a[y1, x1] * fx
        return above * (1 - fy) + below * fy >= ref


def dxt5_alpha(blocks):
    """The 16 alphas of each block: two ends, and three bits a texel between them."""
    a, b = blocks[:, 0].astype(np.float32), blocks[:, 1].astype(np.float32)
    steps = [a, b]
    for k in range(1, 7):
        fine = ((7 - k) * a + k * b) / 7
        coarse = ((5 - k) * a + k * b) / 5 if k < 5 else np.full_like(a, 0.0 if k == 5 else 255.0)
        steps.append(np.where(a > b, fine, coarse))
    steps = np.stack(steps, 1) / 255
    bits = sum(blocks[:, 2 + k].astype(np.uint64) << np.uint64(8 * k) for k in range(6))
    which = np.stack([(bits >> np.uint64(3 * k)) & np.uint64(7) for k in range(16)], 1).astype(np.int64)
    return np.take_along_axis(steps, which, 1)


def dxt1_alpha(blocks):
    """1, and 0 where a block of three colours says see-through."""
    ends = blocks[:, :4].copy().view('<u2')
    bits = blocks[:, 4:].copy().view('<u4')[:, 0]
    which = np.stack([(bits >> np.uint32(2 * k)) & np.uint32(3) for k in range(16)], 1)
    return np.where((ends[:, :1] <= ends[:, 1:2]) & (which == 3), 0.0, 1.0).astype(np.float32)


def has_vertices(mesh):
    """Whether a `converted_model` draws anything."""
    return struct.unpack_from('<I', mesh, 8)[0] > 0


class Surface:
    """A drawn mesh: its corners, their place on the picture, its triangles, and the picture its leaves are cut from (`None`: opaque)."""

    def __init__(self, mesh, picture=None, ref=0.0):
        kind, size, count = struct.unpack_from('<III', mesh)
        if kind != 3 or not count or (size - 4) % count or (size - 4) // count < 28:
            raise ValueError('a drawn mesh with no vertices first')
        stride = (size - 4) // count
        raw = np.frombuffer(mesh, np.uint8, count * stride, 12).reshape(count, stride)
        self.points = raw[:, :12].copy().view('<f4').astype(np.float64)
        self.places = raw[:, 24:28].copy().view('<f2').astype(np.float64)
        kind, _, count = struct.unpack_from('<III', mesh, 8 + size)
        if kind != 4:
            raise ValueError('a drawn mesh with no indices after its vertices')
        self.triangles = np.frombuffer(mesh, '<u2', count, 8 + size + 12).reshape(-1, 3).astype(np.int64)
        self.picture, self.ref = picture, ref


def area(t):
    return np.linalg.norm(np.cross(t[:, 1] - t[:, 0], t[:, 2] - t[:, 0]), axis=1) / 2


def spread(count):
    """For triangles with so many points each: the triangle and the two weights of every point, spread evenly (a sequence, no
    chance in it, so the same plant always gives the same cells)."""
    of = np.repeat(np.arange(len(count)), count)
    k = np.arange(len(of)) - np.repeat(np.cumsum(count) - count, count)
    a = (0.3 + k * 0.7548776662466927 + of * 0.6180339887498949) % 1.0
    b = (0.4 + k * 0.5698402909980532 + of * 0.4142135623730950) % 1.0
    over = a + b > 1
    a[over], b[over] = 1 - a[over], 1 - b[over]
    return of, a[:, None], b[:, None]


def cells(surfaces, rows, scale, at, share=1.0):
    """The leaves of a plant of `surfaces` placed at `at`, turned by `rows` (the rotation's rows i, j, k) and scaled: the keys of
    its cells and the density of each, times `share`."""
    rows, scale, at = np.array(rows), np.array(scale), np.array(at)
    found = []
    for s in surfaces:
        t = ((s.points * scale) @ rows + at)[s.triangles]
        size = area(t)
        count = np.clip(np.ceil(size / POINT_M2), 1, POINTS).astype(np.int64)
        of, a, b = spread(count)
        c = 1 - a - b
        points = t[of, 0] * c + t[of, 1] * a + t[of, 2] * b
        weight = (size / count)[of]
        if s.picture is not None:
            uv = s.places[s.triangles]
            on = uv[of, 0] * c + uv[of, 1] * a + uv[of, 2] * b
            d, e = uv[:, 1] - uv[:, 0], uv[:, 2] - uv[:, 0]
            texels = np.abs(d[:, 0] * e[:, 1] - e[:, 0] * d[:, 1]) / 2 * s.picture.width * s.picture.height
            wide = np.sqrt(np.maximum(size, 1e-10) / np.maximum(texels, 1e-9))  # of a texel on the leaf, m
            level = np.clip(np.round(np.log2(PIXEL_M / wide)), 0, len(s.picture.levels) - 1).astype(np.int64)[of]
            leaf = np.zeros(len(of), bool)
            for n in np.unique(level):
                k = np.nonzero(level == n)[0]
                leaf[k] = s.picture.opaque(n, on[k, 0], on[k, 1], s.ref)
            points, weight = points[leaf], weight[leaf]
        found.append((key(np.floor(points / CELL_M).astype(np.int64)), weight * share / CELL_M ** 3 / 2))
    return together(found)


def key(c):
    if (abs(c + 0.5) > 4096).any():
        raise ValueError(f'a leaf more than {4096 * CELL_M:.0f} m from the origin')
    return ((c[:, 0] + 4096) << 26) + ((c[:, 1] + 4096) << 13) + c[:, 2] + 4096


def together(found):
    """The cells of all of `found`, (keys, densities) each: every key once, its densities added."""
    if not found:
        return np.zeros(0, np.int64), np.zeros(0)
    keys, which = np.unique(np.concatenate([k for k, _ in found]), return_inverse=True)
    return keys, np.bincount(which, np.concatenate([d for _, d in found]), len(keys))


def packed(plants):
    """The file's bytes of a map with the cells of `plants` ([`cells`] each): u32 bricks, u32 cells; the bricks' x, z and y (i16 each, in cells / `BRICK`), all the
    x first; 64 bytes a brick, a bit a cell (`x * 64 + z * 8 + y`, the lowest bit first); a byte a cell with leaves, in that order.
    The bricks are sorted by x, z, y."""
    keys, dens = together(plants)
    c = np.stack([(keys >> 26) - 4096, (keys & 8191) - 4096, ((keys >> 13) & 8191) - 4096], 1)  # x, z, y
    brick = c // BRICK
    in_brick = c - brick * BRICK
    bit = in_brick[:, 0] * 64 + in_brick[:, 1] * 8 + in_brick[:, 2]
    order = np.lexsort((bit, brick[:, 2], brick[:, 1], brick[:, 0]))
    brick, bit, dens = brick[order], bit[order], dens[order]
    first = np.ones(len(brick), bool)
    first[1:] = (brick[1:] != brick[:-1]).any(1)
    of = np.cumsum(first) - 1
    bits = np.zeros((int(first.sum()), BRICK ** 3), np.uint8)
    bits[of, bit] = 1
    byte = np.clip(np.ceil(np.sqrt(np.minimum(dens, DENSEST) / DENSEST) * 255), 1, 255).astype(np.uint8)
    return b''.join([struct.pack('<II', len(bits), len(byte)), brick[first].T.astype('<i2').tobytes(),
                     np.packbits(bits, axis=1, bitorder='little').tobytes(), byte.tobytes()])


def walled(surfaces, vertices):
    """Whether the collision mesh with these `vertices` (its file) holds a bush's leaves: a wall of leaves, not a stem."""
    n = struct.unpack_from('<I', vertices, 4)[0] // 4
    mesh = np.frombuffer(vertices, '<f4', n, 8).reshape(-1, 3)
    inside = whole = 0.0
    for s in surfaces:
        t = s.points[s.triangles]
        size, middle = area(t), t.mean(1)
        whole += size.sum()
        inside += size[((middle >= mesh.min(0) - 0.05) & (middle <= mesh.max(0) + 0.05)).all(1)].sum()
    return whole > 0 and inside / whole >= WALLED
