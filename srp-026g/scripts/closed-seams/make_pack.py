#!/usr/bin/env python3
"""make_pack.py: the content pack closed-seams: roofs whose sheets their makers left centimetres
apart, closed in the meshes themselves (docs/notes/closed-seams.md).

usage: python3 -I make_pack.py --files <folder> --out <packs folder>/closed-seams-<version> [--moved <list>]

--files  a folder with the files of ROOFS' models at their paths as the rows above the pack leave them: the
         stock ones, srp_base_a_frame's of the pack vector-windows (srp-game-data get --out, of players' files).
--out    the new pack's folder: pack.json and files/. Never builds a release patch.
--moved  a list of every vertex moved: from, to, how far, its texture coordinate before and after.

Vector Laboratory's metal roofs are flat sheets and, between them, skylights, with slots of 3 to 82 mm where they meet
(`map-slots` of crates/ao-bake finds them). Of every level of detail:

- a border of a sheet at a slot moves onto the border across it when that is a skylight's, which stays; two sheets meet
  in the middle. Where sheets lie a little over each other in one plane, they end on one line the same way. The metal's texture
  goes on over the added strip; where it would go past the tile's end into its torn, see-through rim, the border keeps
  to the solid side.
- where a corner of one piece lies on another's border, that border gets a vertex there: two triangles then share every
  edge exactly, and no pixel falls between them.
- where a border is laid over a beam or another sheet with air between (2 to 50 mm; the border lies over the
  flange itself, so no move along the sheet closes it to every eye), the sheet gets a rim there, folded from the border
  onto the body. The rim's texture is the strip of the sheet beside the border, mirrored.

The great holes, the rust holes and the broken panes stay, and so does the air over manufactory's concrete walls: its
sheets are 80 mm over those, on beams. The collision is not touched.
"""
import argparse
import hashlib
import importlib.util
import json
import math
from pathlib import Path
import struct
import sys

HELPER = Path(__file__).resolve().parents[1] / 'lobby-bulb/make_pack.py'
spec = importlib.util.spec_from_file_location('bulb_mesh', HELPER)
tools = importlib.util.module_from_spec(spec)
spec.loader.exec_module(tools)

PACK_ID, VERSION = 'closed-seams', '4'
# The pack that made srp_base_a_frame's files before: a pack may only replace a file of one it requires.
REQUIRES = ['vector-windows']
STOCK_DB = 'c74078be702d17113b9ca23f59aa2b0087238481e7f01fb793620d51d875492c'


def f32(value):
    return struct.unpack('<f', struct.pack('<f', value))[0]


# No slot of these roofs is wider (the widest, 82 mm, is manufactory's); no sheet of them is as narrow.
WIDEST = 0.085
# Heights and lines this near are one: the exporter's rounding.
SAME = 0.0006
# A rim goes this deep into what it stands on.
SUNK = 0.003
# A body that lies along a border less than this only crosses it: the widest flange of these roofs is 0.15.
CROSSING = 0.25
# A body carries a sheet with a face within 30 degrees of it (`FACING` of map-slots).
FACING = 0.866


class Mesh:
    def __init__(self, blob):
        self.chunks, at = [], 0
        while at < len(blob):
            kind, size = struct.unpack_from('<II', blob, at)
            self.chunks.append((kind, blob[at + 8:at + 8 + size]))
            at += 8 + size
        chunks = dict(self.chunks)
        count, = struct.unpack_from('<I', chunks[3])
        stride = (len(chunks[3]) - 4) // count
        assert stride == 28 and len(chunks[3]) == 4 + count * stride
        self.vertices = [bytearray(chunks[3][4 + i * stride:4 + (i + 1) * stride]) for i in range(count)]
        self.triangles = [tuple(t) for t in struct.iter_unpack('<3H', chunks[4][4:])]
        self.stock = count, len(self.triangles)
        self.path, self.count, self.far = None, 0, 0.0

    def place(self, i):
        return struct.unpack_from('<3f', self.vertices[i])

    def uv(self, i):
        return struct.unpack_from('<2e', self.vertices[i], 24)

    def blob(self):
        out = b''
        for kind, body in self.chunks:
            if kind == 3:
                body = struct.pack('<I', len(self.vertices)) + b''.join(self.vertices)
            if kind == 4:
                body = struct.pack('<I', 3 * len(self.triangles)) + b''.join(struct.pack('<3H', *t) for t in self.triangles)
            out += struct.pack('<II', kind, len(body)) + body
        return out


def nearest(value, lines, reach):
    line = min(lines, key=lambda one: abs(one - value), default=value)
    return line if abs(line - value) <= reach else value


class Side:
    """The borders of one piece along one line (x or z of the model): where it is, which way is out, what it spans."""

    def __init__(self, piece, axis, at, out, fixed):
        self.piece, self.axis, self.at, self.out, self.fixed = piece, axis, at, out, fixed
        self.spans, self.corners, self.to = [], set(), at if fixed else None

    def faces(self, other):
        """Whether `other` is across a slot from it (or a little over it), somewhere along both."""
        return (other.axis == self.axis and other.out == -self.out
                and abs(other.at - self.at) <= WIDEST
                and any(min(b, d) - max(a, c) > 0.02 for a, b in self.spans for c, d in other.spans))


def pieces(mesh):
    """The mesh's triangles by what they hang together with, by the places of their corners."""
    above = {}

    def root(place):
        while above.setdefault(place, place) != place:
            place = above[place]
        return place
    for t in mesh.triangles:
        a, b, c = (mesh.place(i) for i in t)
        above[root(a)] = root(b)
        above[root(b)] = root(c)
    out = {}
    for t in mesh.triangles:
        out.setdefault(root(mesh.place(t[0])), []).append(t)
    return list(out.values())


def sides(mesh, piece, height, fixed):
    """A piece's borders at `height` that run along x or z."""
    edges = {}
    for t in piece:
        for a, b, c in ((t[0], t[1], t[2]), (t[1], t[2], t[0]), (t[2], t[0], t[1])):
            key = frozenset((mesh.place(a), mesh.place(b)))
            edges.setdefault(key, []).append((a, b, mesh.place(c)))
    found = []
    middle = [sum(mesh.place(i)[k] for t in piece for i in t) / (3 * len(piece)) for k in range(3)]
    for uses in edges.values():
        a, b, across = uses[0]
        p, q = mesh.place(a), mesh.place(b)
        if len(uses) != 1 or max(abs(p[1] - height), abs(q[1] - height)) > SAME:
            continue
        for axis, along in ((0, 2), (2, 0)):
            # A sheet's border strays from its line by the millimetres its makers left; the store hall's most is 8.
            if abs(p[along] - q[along]) < 0.05 or abs(p[axis] - q[axis]) > 0.012:
                continue
            inner = middle[axis] if fixed else across[axis]
            at = (p[axis] + q[axis]) / 2
            # An upright piece (a skylight's end) has its slot on either side.
            for out in (1, -1) if abs(at - inner) < 0.01 else (1,) if at > inner else (-1,):
                side = next((s for s in found if (s.axis, s.out) == (axis, out) and abs(s.at - at) < 0.02), None)
                if side is None:
                    side = Side(piece, axis, at, out, fixed)
                    found.append(side)
                side.spans.append(sorted((p[along], q[along])))
                side.corners |= {p, q}
    return found


def settle(all_sides):
    """Where each side goes: onto the fixed border across the slot (the farthest, where there are two); else where the
    side across from it went; two that face each other alone meet in the middle."""
    across = {id(s): [o for o in all_sides if s.faces(o) or o.faces(s)] for s in all_sides}
    while True:
        ready = []
        for s in all_sides:
            known = [o.to for o in across[id(s)] if o.to is not None]
            if s.to is None and known:
                ready.append((s, max(known) if s.out > 0 else min(known)))
        if ready:
            for s, to in ready:
                s.to = to
            continue
        left = next((s for s in all_sides if s.to is None and across[id(s)]), None)
        if left is None:
            break
        group, todo = {}, [left]
        while todo:
            s = todo.pop()
            if id(s) not in group:
                group[id(s)] = s
                todo += across[id(s)]
        ats = [s.at for s in group.values()]
        if max(ats) - min(ats) > WIDEST:
            sys.exit(f'slots that run into one another at {min(ats)}..{max(ats)}')
        for s in group.values():
            s.to = (min(ats) + max(ats)) / 2
    # Two sheets along one border that followed skylights on different lines: the one that ends short goes on to the
    # other (under its own skylight's foot).
    while True:
        short = next(((s, o) for s in all_sides if not s.fixed for o in across[id(s)]
                      if not o.fixed and (o.to - s.to) * s.out > 1e-6), None)
        if short is None:
            return
        short[0].to = short[1].to


def close_sheets(moving, staying, height):
    """The flat sheets at `height` of the meshes `moving` go up to what is across their slots. Returns what moved."""
    sheets, all_sides, moved = [], [], []
    for mesh, stays in [(m, False) for m in moving] + [(m, True) for m in staying]:
        for piece in pieces(mesh):
            # A sheet may have a corner bent up; an upright piece has no triangle that lies at the height.
            flat = any(all(abs(mesh.place(i)[1] - height) <= SAME for i in t) for t in piece)
            fixed = stays or not flat
            of = sides(mesh, piece, height, fixed)
            all_sides += of
            if not fixed:
                sheets.append((mesh, piece, of))
    settle(all_sides)
    for mesh, piece, of in sheets:
        place = {i: mesh.place(i) for t in piece for i in t}
        uvs = {i: mesh.uv(i) for i in place}

        def area(t):
            a, b, c = (place[i] for i in t)
            return (b[0] - a[0]) * (c[2] - a[2]) - (c[0] - a[0]) * (b[2] - a[2])
        for i in sorted(place):
            to = list(place[i])
            for side in of:
                if side.to is not None and place[i] in side.corners:
                    to[side.axis] = side.to
            to = tuple(map(f32, to))
            if to == place[i]:
                continue
            (x, y, z) = place[i]
            a, b, c = max((t for t in piece if i in t), key=lambda t: abs(area(t)))
            dx, dz = to[0] - x, to[2] - z
            along = (dx * (place[c][2] - place[a][2]) - dz * (place[c][0] - place[a][0])) / area((a, b, c))
            across = ((place[b][0] - place[a][0]) * dz - (place[b][2] - place[a][2]) * dx) / area((a, b, c))
            uv = [uvs[i][k] + along * (uvs[b][k] - uvs[a][k]) + across * (uvs[c][k] - uvs[a][k]) for k in (0, 1)]
            # metal_bare's rows before v = n and n + 1/2 are torn: a sheet that begins there stays a texel of the
            # 256-texel level (the one read at a hall's distances) off them.
            torn = round(uvs[i][1] * 2) / 2
            if abs(uvs[i][1] - torn) < 0.01 and sum(uv[1] for uv in uvs.values()) / len(uvs) > torn:
                uv[1] = max(uv[1], torn + 1 / 256)
            struct.pack_into('<3f', mesh.vertices[i], 0, *to)
            struct.pack_into('<2e', mesh.vertices[i], 24, *uv)
            moved.append((mesh, i, place[i], to, uvs[i], mesh.uv(i)))
    return moved


def share_edges(meshes, height, held):
    """One place for what lies on a line, and a vertex on every border where another piece's corner meets it. `held`:
    meshes that keep their places."""
    def low(mesh):
        return [i for i in {i for t in mesh.triangles for i in t} if abs(mesh.place(i)[1] - height) <= SAME]
    lines = [{}, {}, {}]
    for mesh in held + meshes:
        for i in low(mesh):
            for axis, value in enumerate(mesh.place(i)):
                lines[axis].setdefault(value, value)
    kept = [{mesh.place(i)[axis] for mesh in held for i in low(mesh)} for axis in range(3)]
    for axis, values in enumerate(lines):
        first = None
        for value in sorted(values):
            if first is None or value - first > SAME:
                first = min((k for k in kept[axis] if 0 <= k - value <= SAME), default=value)
            values[value] = first
    corners = set()
    for mesh in held:
        corners |= {mesh.place(i) for i in low(mesh)}
    for mesh in meshes:
        for i in low(mesh):
            at = tuple(lines[axis][value] for axis, value in enumerate(mesh.place(i)))
            struct.pack_into('<3f', mesh.vertices[i], 0, *at)
            corners.add(at)
    for mesh in meshes:
        made, out = {}, []
        for t in mesh.triangles:
            ring = []
            for a, b in zip(t, t[1:] + t[:1]):
                ring.append(a)
                ring += [vertex(mesh, made, a, b, share, corner) for share, corner in between(mesh, a, b, corners)]
            out += ears(mesh, ring) if len(ring) > 3 else [t]
        mesh.triangles = out


def between(mesh, a, b, corners):
    """The corners of others strictly inside the edge a b, which runs along x or z, and how far along it."""
    a, b = mesh.place(a), mesh.place(b)
    if a[1] != b[1]:
        return []
    for along, over in ((0, 2), (2, 0)):
        if a[over] == b[over] and a[along] != b[along]:
            low, high = sorted((a[along], b[along]))
            return sorted(((c[along] - a[along]) / (b[along] - a[along]), c) for c in corners
                          if c[1] == a[1] and c[over] == a[over] and low < c[along] < high)
    return []


def vertex(mesh, made, a, b, share, corner):
    if (b, a, corner) in made:
        return made[b, a, corner]
    new = bytearray(mesh.vertices[a])   # a flat piece: one normal and tangent
    struct.pack_into('<3f', new, 0, *corner)
    struct.pack_into('<2e', new, 24, *(p + (q - p) * share for p, q in zip(mesh.uv(a), mesh.uv(b))))
    mesh.vertices.append(new)
    made[a, b, corner] = len(mesh.vertices) - 1
    return made[a, b, corner]


def ears(mesh, ring):
    """A triangle with vertices on its sides as triangles, none without an area."""
    out = []

    def shape(a, b, c):
        a, b, c = mesh.place(a), mesh.place(b), mesh.place(c)
        e, h = [q - p for p, q in zip(a, b)], [q - p for p, q in zip(a, c)]
        n = e[1] * h[2] - e[2] * h[1], e[2] * h[0] - e[0] * h[2], e[0] * h[1] - e[1] * h[0]
        side = max(sum((q - p) ** 2 for p, q in zip(u, v)) for u, v in ((a, b), (b, c), (a, c)))
        return sum(v * v for v in n) ** .5 / side if side else 0
    while len(ring) > 3:
        best = None
        for k in range(len(ring)):
            ear = ring[k - 1], ring[k], ring[(k + 1) % len(ring)]
            rest = ring[:k] + ring[k + 1:]
            if max(shape(rest[0], p, q) for p, q in zip(rest[1:], rest[2:])) < 1e-6 or shape(*ear) < 1e-6:
                continue
            if best is None or shape(*ear) > best[0]:
                best = shape(*ear), k, ear
        out.append(best[2])
        del ring[best[1]]
    return out + [tuple(ring)]


def faces_of(blob):
    """The triangles of any surface, as their corners' places."""
    chunks, at = {}, 0
    while at < len(blob):
        kind, size = struct.unpack_from('<II', blob, at)
        chunks[kind] = blob[at + 8:at + 8 + size]
        at += 8 + size
    count, = struct.unpack_from('<I', chunks[3])
    stride = (len(chunks[3]) - 4) // count
    places = [struct.unpack_from('<3f', chunks[3], 4 + i * stride) for i in range(count)]
    return [tuple(places[i] for i in t) for t in struct.iter_unpack('<3H', chunks[4][4:])]


class Bodies:
    """What the sheets at `height` can lie on: the faces near it that are level enough, by where they are."""

    def __init__(self, faces, height):
        self.cells, self.height = {}, height
        for a, b, c in faces:
            ys = a[1], b[1], c[1]
            if min(ys) > height + WIDEST or max(ys) < height - WIDEST or all(abs(y - height) <= SAME for y in ys):
                continue
            e, h = [q - p for p, q in zip(a, b)], [q - p for p, q in zip(a, c)]
            n = e[1] * h[2] - e[2] * h[1], e[2] * h[0] - e[0] * h[2], e[0] * h[1] - e[1] * h[0]
            size = math.hypot(*n)
            if size == 0 or abs(n[1]) < FACING * size:
                continue
            xs, zs = [p[0] for p in (a, b, c)], [p[2] for p in (a, b, c)]
            for x in range(math.floor(min(xs)), math.floor(max(xs)) + 1):
                for z in range(math.floor(min(zs)), math.floor(max(zs)) + 1):
                    self.cells.setdefault((x, z), []).append((a, b, c, n))

    def at(self, x, z, side):
        """The height of the nearest face straight over (`side` 1) or under (-1) the place, None where there is none."""
        best = None
        for a, b, c, n in self.cells.get((math.floor(x), math.floor(z)), ()):
            sides = [(q[0] - p[0]) * (z - p[2]) - (q[2] - p[2]) * (x - p[0]) for p, q in ((a, b), (b, c), (c, a))]
            if min(sides) < 0 < max(sides):
                continue
            y = a[1] - (n[0] * (x - a[0]) + n[2] * (z - a[2])) / n[1]
            off = (y - self.height) * side
            if SAME < off <= WIDEST and (best is None or off < abs(best - self.height)):
                best = y
        return best


def along(bodies, a, b, side, inward):
    """The runs of the border a b that a body lies along, over or under it or the sheet's last WIDEST behind it (the way
    `inward`: a border hangs over the flange it lies on by a centimetre or two in places): lists of (share along it, the body's height), straight
    between them."""
    long = math.dist(a, b)

    def at(share):
        x, z = a[0] + (b[0] - a[0]) * share, a[2] + (b[2] - a[2]) * share
        ways = (WIDEST * k / 17 for k in range(18))   # every 5 mm: a flange is 80 or more
        return next((y for y in (bodies.at(x + inward[0] * w, z + inward[1] * w, side) for w in ways) if y is not None), None)

    def edge(inside, outside):
        for _ in range(20):
            half = (inside + outside) / 2
            inside, outside = (half, outside) if at(half) is not None else (inside, half)
        return inside
    steps = max(1, math.ceil(long / 0.01))
    # The ends themselves lie on the lines of what the border was joined to: just inside of them.
    shares = [min(max(k / steps, 1e-5), 1 - 1e-5) for k in range(steps + 1)]
    runs, run = [], []
    for k, share in enumerate(shares):
        y = at(share)
        if y is not None:
            if not run and k:
                first = edge(share, shares[k - 1])
                run.append((first, at(first)))
            run.append((share, y))
        elif run:
            last = edge(shares[k - 1], share)
            run.append((last, at(last)))
            runs.append(run)
            run = []
    if run:
        runs.append(run)
    out = []
    for run in runs:
        if (run[-1][0] - run[0][0]) * long < min(CROSSING, 0.9 * long):
            continue
        kept, first = [run[0]], 0
        for k in range(1, len(run)):
            last = k == len(run) - 1

            def strays(to):
                (s, y), (t, v) = run[first], run[to]
                return any(abs(y + (v - y) * (u - s) / (t - s) - w) > 0.0005 for u, w in run[first + 1:to]) if t > s else False
            if not last and strays(k + 1):
                kept.append(run[k])
                first = k
        kept.append(run[-1])
        # An end within 2 mm of the border's own is that corner.
        near = min(0.002 / long, 0.25)
        kept = [(0.0 if s <= near else 1.0 if s >= 1 - near else s, y) for s, y in kept]
        out.append([one for k, one in enumerate(kept) if k == 0 or one[0] > kept[k - 1][0]])
    return out


def cut(t, points):
    """The triangle with vertices on its sides (`points`: all of a side's, its ends too) as triangles."""
    for a, b, c in (t, t[1:] + t[:1], t[2:] + t[:2]):
        if (a, b) in points:
            rest = {side: on for side, on in points.items() if side != (a, b)}
            return [one for p, q in zip(points[a, b], points[a, b][1:]) for one in cut((p, q, c), rest)]
    return [t]


def lay_down(meshes, others, bodies, height):
    """The rims: from every border at `height` that lies along a body, down (or up) onto it. `others`: meshes of the
    same roof that are not to change, whose sheets and borders count. Returns how many metres of each mesh's."""
    edges, flats = {}, []
    for mesh in meshes + others:
        for t in mesh.triangles:
            places = [mesh.place(i) for i in t]
            if all(abs(p[1] - height) <= SAME for p in places):
                flats.append(places)
            for a, b in zip(places, places[1:] + places[:1]):
                if abs(a[1] - height) <= SAME and abs(b[1] - height) <= SAME:
                    edges[frozenset((a, b))] = edges.get(frozenset((a, b)), 0) + 1

    def covered(x, z):
        return any(not min(sides) < 0 < max(sides) for sides in (
            [(q[0] - p[0]) * (z - p[2]) - (q[2] - p[2]) * (x - p[0]) for p, q in zip(f, f[1:] + f[:1])] for f in flats))
    made = {}
    for mesh in meshes:
        out, rims = [], []
        for t in mesh.triangles:
            points = {}
            for a, b, c in ((t[0], t[1], t[2]), (t[1], t[2], t[0]), (t[2], t[0], t[1])):
                p, q, o = mesh.place(a), mesh.place(b), mesh.place(c)
                if edges.get(frozenset((p, q))) != 1:
                    continue
                long = math.dist(p, q)
                if long == 0:
                    continue
                # Out of the sheet, level; an upright piece's border has none and gets no rim.
                nx, nz = (q[2] - p[2]) / long, (p[0] - q[0]) / long
                back = (o[0] - p[0]) * nx + (o[2] - p[2]) * nz
                if abs(back) < 0.001:
                    continue
                if back > 0:
                    nx, nz, back = -nx, -nz, -back
                x, z = (p[0] + q[0]) / 2 + nx * 0.005, (p[2] + q[2]) / 2 + nz * 0.005
                if covered(x, z):
                    continue
                runs = [run for side in (-1, 1) for run in along(bodies, p, q, side, (-nx, -nz)) if len(run) > 1]
                if not runs:
                    continue
                part = ((o[0] - p[0]) * (q[0] - p[0]) + (o[2] - p[2]) * (q[2] - p[2])) / long / long
                u, v, w = mesh.uv(a), mesh.uv(b), mesh.uv(c)
                # The texture a metre back from the border, square to it.
                inward = [(w[k] - u[k] - part * (v[k] - u[k])) / -back for k in (0, 1)]
                # The sheet's border gets a vertex wherever a rim's has one.
                tops = {0.0: a, 1.0: b}
                for share in sorted({share for run in runs for share, _ in run} - {0.0, 1.0}):
                    new = bytearray(mesh.vertices[a])
                    struct.pack_into('<3f', new, 0, *(p[k] + (q[k] - p[k]) * share for k in range(3)))
                    struct.pack_into('<2e', new, 24, *(u[k] + (v[k] - u[k]) * share for k in (0, 1)))
                    mesh.vertices.append(new)
                    tops[share] = len(mesh.vertices) - 1
                points[a, b] = [tops[share] for share in sorted(tops)]
                for run in runs:
                    upper, lower = [], []
                    for share in sorted(share for share in tops if run[0][0] <= share <= run[-1][0]):
                        (s, y), (e, z) = next((m, n) for m, n in zip(run, run[1:]) if m[0] <= share <= n[0])
                        down = y + (z - y) * (share - s) / (e - s) - height
                        down += math.copysign(SUNK, down)
                        low = bytearray(mesh.vertices[tops[share]])
                        at = mesh.place(tops[share])
                        struct.pack_into('<3f', low, 0, at[0], at[1] + down, at[2])
                        struct.pack_into('<2e', low, 24, *(m + i * abs(down) for m, i in zip(mesh.uv(tops[share]), inward)))
                        mesh.vertices.append(low)
                        upper.append(tops[share])
                        lower.append(len(mesh.vertices) - 1)
                    # Turned as the sheet goes on over the fold: its under side is seen from under it.
                    for k in range(len(upper) - 1):
                        rims += [(upper[k + 1], upper[k], lower[k]), (upper[k + 1], lower[k], lower[k + 1])]
                    made.setdefault(mesh.path, []).append((
                        long * (run[-1][0] - run[0][0]), min(abs(y - height) for _, y in run), max(abs(y - height) for _, y in run),
                        *(tuple(p[k] + (q[k] - p[k]) * run[at][0] for k in range(3)) for at in (0, -1))))
            out += cut(t, points)
        mesh.triangles = out + rims
    return made


class Roof:
    """Models that stand as one roof: each one's sheets (they move) and skylights (they stay), and the surfaces of
    them all that sheets are laid on. `joined`: its sheets lie at one height and join; else they are loose
    patches at many, and only their borders on `on` are closed."""

    def __init__(self, *models, on, joined=True):
        self.models, self.on, self.joined = models, on, joined


ROOFS = [
    Roof(('level/07/storage', ['metal_bare_s'], ['windows_factory_s']), ('level/07/storage_roof', ['metal_bare_s'], []),
         on=['metal_radio_04_rust_vc']),
    Roof(('level/07/manufactory', ['metal_bare_s'], ['windows_factory_s']),
         on=['metal_radio_04_rust_vc']),
    Roof(('level/07/srp_base_a_frame', ['metal_bare_s'], ['windows_factory_s']), on=['metal_radio_04_rust_vc']),
    Roof(('level/07/centre_lab_out', ['metal_bare_s'], ['windows']), on=['metal_column_05_s']),
    Roof(('level/07/base_v_centerlab', ['metal_bare_s'], []), on=['metal_column_03_s'], joined=False),
]


def widen(props, places):
    """The surface's box and sphere hold every place."""
    kind, low = tools.get(props, 'bounding_box/min')
    high = tools.get(props, 'bounding_box/max')[1]
    tools.put(props, 'bounding_box/min', (kind, [min(v, *(p[k] for p in places)) for k, v in enumerate(low)]))
    tools.put(props, 'bounding_box/max', (kind, [max(v, *(p[k] for p in places)) for k, v in enumerate(high)]))
    kind, bits = tools.get(props, 'bounding_sphere/radius')
    middle = tools.get(props, 'bounding_sphere/center')[1]
    radius = max(struct.unpack('<f', struct.pack('<I', bits))[0], *(math.dist(middle, p) for p in places))
    tools.put(props, 'bounding_sphere/radius', (kind, struct.unpack('<I', struct.pack('<f', radius))[0]))


def heights_of(meshes):
    """The heights of the flat sheets."""
    found = []
    for mesh in meshes:
        for piece in pieces(mesh):
            ys = [mesh.place(i)[1] for t in piece for i in t]
            if max(ys) - min(ys) <= SAME and all(abs(ys[0] - h) > SAME for h in found):
                found.append(ys[0])
    return sorted(found)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument('--files', type=Path, required=True)
    ap.add_argument('--out', type=Path, required=True)
    ap.add_argument('--moved', type=Path)
    args = ap.parse_args()
    files, stock, lines = {}, {}, []

    def load(model, name):
        path = f'models/{model}.model/render/{name}/'
        blob = args.files / (path + 'converted_model')
        if not blob.exists():
            return None
        for part in ('converted_model', 'export_properties'):
            stock[path + part] = (args.files / (path + part)).read_bytes()
        mesh = Mesh(stock[path + 'converted_model'])
        mesh.path = path
        return mesh

    def bodies_of(roof, level):
        found = []
        for model, *_ in roof.models:
            for name in roof.on:
                for one in (level + name, name):   # drawn at every distance where it has no lesser one
                    path = args.files / f'models/{model}.model/render/{one}/converted_model'
                    if path.exists():
                        found += faces_of(path.read_bytes())
                        break
        return found

    for roof in ROOFS:
        near = {}
        for level in ('', 'lod1_'):
            moving, staying, held = [], [], []
            for model, sheets, skylights in roof.models:
                for names, into in ((sheets, moving), (skylights, staying)):
                    for name in names:
                        mesh = load(model, level + name)
                        if mesh is not None:
                            into.append(mesh)
                            near.setdefault((model, name), mesh)
                        elif (model, name) in near:   # drawn at every distance
                            held.append(near[model, name])
            heights = heights_of(moving)   # before the sheets are joined to pieces that are bent up
            for height in heights if roof.joined else []:
                moved = close_sheets(moving, staying + held, height)
                if moved:
                    share_edges(moving + staying, height, held)
                for mesh, i, p, q, u, v in moved:
                    mm = math.dist(p, q) * 1000
                    lines.append(f'{mesh.path}\t{i}\t{p[0]:.4f} {p[1]:.4f} {p[2]:.4f}\t{q[0]:.4f} {q[2]:.4f}\t{mm:.1f} mm\tuv {u[0]:.4f} {u[1]:.4f}\t{v[0]:.4f} {v[1]:.4f}')
                    mesh.far = max(mesh.far, mm)
                    mesh.count += 1
            on = bodies_of(roof, level)
            for height in heights:
                sheets = [tuple(mesh.place(i) for i in t) for mesh in moving + staying + held for t in mesh.triangles]
                # A sheet's corner that is bent up opens the roof there and carries nothing.
                sheets = [f for f in sheets if max(p[1] for p in f) - min(p[1] for p in f) <= SAME]
                for path, rims in lay_down(moving + staying, held, Bodies(on + (sheets if roof.joined else []), height), height).items():
                    for long, least, most, p, q in rims:
                        lines.append(f'{path}\trim\t{p[0]:.3f} {p[1]:.3f} {p[2]:.3f}\t{q[0]:.3f} {q[1]:.3f} {q[2]:.3f}\t{long:.2f} m\t{least * 1000:.1f} to {most * 1000:.1f} mm')
                    print(f'{path}: at {height:.3f} rims along {sum(rim[0] for rim in rims):.1f} m of borders')
            for mesh in moving + staying:
                if mesh.blob() == stock[mesh.path + 'converted_model']:
                    continue
                props = tools.parse(bytearray(stock[mesh.path + 'export_properties']))
                assert (tools.get(props, 'source/vertices')[1], tools.get(props, 'source/primitives')[1]) == mesh.stock, mesh.path
                tools.put(props, 'source/vertices', (tools.T_INT, len(mesh.vertices)))
                tools.put(props, 'source/primitives', (tools.T_INT, len(mesh.triangles)))
                widen(props, [mesh.place(i) for i in {i for t in mesh.triangles for i in t}])
                files[mesh.path + 'converted_model'] = mesh.blob()
                files[mesh.path + 'export_properties'] = tools.serialize(props)
                print(f'{mesh.path}: {mesh.count} vertices moved, at most {mesh.far:.1f} mm; {mesh.stock[1]} -> {len(mesh.triangles)} triangles')
    for path, data in files.items():
        out = args.out / 'files' / path
        out.parent.mkdir(parents=True, exist_ok=True)
        out.write_bytes(data)
    pack = {'format_version': 1, 'id': PACK_ID, 'version': VERSION, 'target_build': '0.26g',
            'description': 'Slots between pieces meant as one surface, closed in the meshes: the metal roofs of Vector Laboratory, and the air '
                           'under their borders on the beams. '
                           'Made by srp-026g/scripts/closed-seams/make_pack.py.',
            'base_db_sha256': STOCK_DB,
            'requires': REQUIRES,
            'operations': [{'op': 'replace_file', 'path': path, 'base_sha256': hashlib.sha256(stock[path]).hexdigest()}
                           for path in sorted(files)]}
    (args.out / 'pack.json').write_text(json.dumps(pack, indent=2) + '\n')
    if args.moved:
        args.moved.write_text('\n'.join(lines) + '\n')


if __name__ == '__main__':
    main()
