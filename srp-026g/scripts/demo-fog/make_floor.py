#!/usr/bin/env python3
"""The floor the demo fog flows on (#5079, docs/notes/anomaly-demos.md "The fog"), from a map's collision.

    make_floor.py <level_07_day_4.mapdata> <out.bin> [--picture <out.png>]

The input is `mapdata-dump`'s file of Vector Laboratory (crates/mapdata: the game's own collision). The
output is committed as client-patches/rust/patches/src/demo_zone/fog_floor.bin; it is made again only when
the place, the cells or this script change. Needs numpy (and PIL for the picture).

The box is cut into square cells seen from above. A cell has a floor on up to two storeys: the hall, and
what is under it (the stair, the tunnel, the cellar). A place of a storey is a floor with half a metre free
over it that the source can reach; in the hall only so far from the source. Between two neighbouring places
there is a way unless a face stands between them at every one of LOOKS over the higher floor, so a railing's
bars let the fog through and a wall or a boiler does not; nor is there one from the hall's edge to a floor
that has a ceiling in between.

The file, little-endian: u16 magic, columns, rows, places, sources; f32 cell, x, z, y (the box's corner and
the height floors are measured from); then for each place, in the order of the cells (row by row, the lower
storey first): u16 cell | storey << 15, u16 floor (mm), u16 the place to its right, u16 the one in the
next row (FFFFh none); then the sources' places, u16 each.
"""
import argparse
from pathlib import Path
import struct
import sys

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / 'artefact-hunt'))
import floors  # noqa: E402

MAGIC = 0x4F46
CELL = 0.2
X, Z, COLUMNS, ROWS = 41.0, -30.0, 160, 125
LOWEST, HIGHEST = 14.4, 21.4
STOREY = 20.55                  # the hall's floor is at 20.76, the stair's first step under it at 20.26
ROOM = 0.5
CLEAR = 1.5                     # so much is room under anything, a plank's upper face too
LOOKS = (0.12, 0.3, 0.5)
DEEPEST_FALL = 6.0
SOURCE, SOURCE_RADIUS = (59.6, -25.2), 1.1      # in the hall, before the stair's first step
HALL_RADIUS = 12.0              # demo_zone/fog.rs thins the fog before it
NONE = 0xFFFF


def triangles(path):
    """Every face a body or a bullet meets in the box, wound so that a floor's normal points up: (n, 3, 3)."""
    data = floors.load(path)
    low = np.array([X - 1, LOWEST - 1, Z - 1])
    high = np.array([X + COLUMNS * CELL + 1, HIGHEST + 2, Z + ROWS * CELL + 1])
    out, models = [], {}
    for library, position, angles, cgroup, cmask in data['placements']:
        if not (cgroup & 2 and cmask & 4 or cgroup & 8 and cmask & 16):
            continue
        if library not in models:
            _, vertices, indices, _ = data['libraries'][library]
            models[library] = np.array(vertices, float).reshape(-1, 3), np.array(indices, int).reshape(-1, 3)
        vertices, indices = models[library]
        if not len(indices):
            continue
        faces = (vertices @ np.array(floors.rotation(angles)) + np.array(position))[indices]
        out.append(faces[((faces.max(1) > low) & (faces.min(1) < high)).all(1)])
    faces = np.concatenate(out)
    normal = np.cross(faces[:, 1] - faces[:, 0], faces[:, 2] - faces[:, 0])
    return faces[np.linalg.norm(normal, axis=1) > 1e-9]


def columns(faces):
    """The faces over each cell's middle: a list of (height, its normal's y) for each cell, lowest first."""
    out = [[] for _ in range(COLUMNS * ROWS)]
    for a, b, c in faces:
        normal = np.cross(b - a, c - a)
        if abs(normal[1]) < 1e-9:
            continue
        low, high = np.minimum(np.minimum(a, b), c), np.maximum(np.maximum(a, b), c)
        i = np.arange(max(int(np.ceil((low[0] - X) / CELL - 0.5)), 0), min(int((high[0] - X) / CELL + 0.5), COLUMNS))
        j = np.arange(max(int(np.ceil((low[2] - Z) / CELL - 0.5)), 0), min(int((high[2] - Z) / CELL + 0.5), ROWS))
        if not len(i) or not len(j):
            continue
        i, j = (v.ravel() for v in np.meshgrid(i, j))
        x, z = X + (i + 0.5) * CELL, Z + (j + 0.5) * CELL
        area = (b[0] - a[0]) * (c[2] - a[2]) - (c[0] - a[0]) * (b[2] - a[2])
        u = ((x - a[0]) * (c[2] - a[2]) - (c[0] - a[0]) * (z - a[2])) / area
        v = ((b[0] - a[0]) * (z - a[2]) - (x - a[0]) * (b[2] - a[2])) / area
        for k in np.nonzero((u >= -1e-6) & (v >= -1e-6) & (u + v <= 1 + 1e-6))[0]:
            y = a[1] + u[k] * (b[1] - a[1]) + v[k] * (c[1] - a[1])
            out[j[k] * COLUMNS + i[k]].append((float(y), normal[1] / np.linalg.norm(normal)))
    for column in out:
        column.sort()
    return out


def places(columns):
    """{(cell, storey): height}: each storey's floor with room over it, which is not inside a solid: the next face
    over it is a ceiling, or far."""
    out = {}
    for cell, column in enumerate(columns):
        for n, (y, level) in enumerate(column):
            if level < 0.5 or not LOWEST < y < HIGHEST:
                continue
            over, faces = next(((h, up) for h, up in column[n + 1:] if h > y + 0.02), (np.inf, -1))
            storey = int(y > STOREY)
            x, z = X + (cell % COLUMNS + 0.5) * CELL, Z + (cell // COLUMNS + 0.5) * CELL
            if storey and np.hypot(x - SOURCE[0], z - SOURCE[1]) > HALL_RADIUS:
                continue
            if over - y >= (ROOM if faces < 0 else CLEAR) and (cell, storey) not in out:
                out[cell, storey] = y
    return out


def ways(floor, faces):
    """{(place, step): place}: the ways right (step 1) and to the next row (step COLUMNS) that no wall closes."""
    pairs = []
    for (cell, storey), y in floor.items():
        for step in (1, COLUMNS):
            if step == 1 and cell % COLUMNS == COLUMNS - 1 or cell + step >= COLUMNS * ROWS:
                continue
            # The storey next door whose floor is nearest; a fall from the hall's edge counts.
            near = [(abs(floor[cell + step, s] - y), s) for s in (0, 1) if (cell + step, s) in floor]
            if near and min(near)[0] < DEEPEST_FALL:
                pairs.append(((cell, storey), step, (cell + step, min(near)[1])))
    middle = lambda cell: np.array([X + (cell % COLUMNS + 0.5) * CELL, 0, Z + (cell // COLUMNS + 0.5) * CELL])
    bins = {}
    low, high = faces.min(1), faces.max(1)
    for n in range(len(faces)):
        for i in range(int((low[n, 0] - X) // 1), int((high[n, 0] - X) // 1) + 1):
            for j in range(int((low[n, 2] - Z) // 1), int((high[n, 2] - Z) // 1) + 1):
                bins.setdefault((i, j), []).append(n)
    bins = {k: faces[np.array(v)] for k, v in bins.items()}

    def meets(start, end):
        """Whether a face crosses the segment."""
        mid = (start + end) / 2
        near = bins.get((int((mid[0] - X) // 1), int((mid[2] - Z) // 1)))
        if near is None:
            return False
        way = end - start
        e1, e2, s = near[:, 1] - near[:, 0], near[:, 2] - near[:, 0], start - near[:, 0]
        h = np.cross(way, e2)
        det = (e1 * h).sum(1)
        with np.errstate(all='ignore'):
            u = (s * h).sum(1) / det
            q = np.cross(s, e1)
            v = (q * way).sum(1) / det
            t = (e2 * q).sum(1) / det
        return bool(((np.abs(det) > 1e-12) & (u >= 0) & (v >= 0) & (u + v <= 1) & (t >= 0) & (t <= 1)).any())

    up = np.array([0.0, 1.0, 0.0])
    out = {}
    for a, step, b in pairs:
        top, bottom = max(floor[a], floor[b]), min(floor[a], floor[b])
        pa, pb = middle(a[0]), middle(b[0])
        if all(meets(pa + up * (top + look), pb + up * (top + look)) for look in LOOKS):
            continue
        # A fall needs the lower place open up to the higher one.
        lower = pa if floor[a] < floor[b] else pb
        if top - bottom > ROOM and meets(lower + up * (bottom + 0.05), lower + up * (top + LOOKS[0])):
            continue
        out[a, step] = b
    return out


def reached(floor, ways):
    """The places the source reaches, never up more than half a metre at once."""
    beside = {}
    for (a, _), b in ways.items():
        if floor[b] - floor[a] <= ROOM:
            beside.setdefault(a, []).append(b)
        if floor[a] - floor[b] <= ROOM:
            beside.setdefault(b, []).append(a)
    centre = lambda cell: (X + (cell % COLUMNS + 0.5) * CELL, Z + (cell // COLUMNS + 0.5) * CELL)
    sources = [p for p in floor if p[1] == 1 and np.hypot(centre(p[0])[0] - SOURCE[0], centre(p[0])[1] - SOURCE[1]) < SOURCE_RADIUS]
    seen, todo = set(sources), list(sources)
    while todo:
        for b in beside.get(todo.pop(), ()):
            if b not in seen:
                seen.add(b)
                todo.append(b)
    return seen, sources


def picture(path, order, floor, links):
    from PIL import Image
    size, out = 6, []
    for storey, (low, high) in enumerate(((14.8, 20.5), (20.6, 21.3))):
        image = np.full((ROWS * size, COLUMNS * size, 3), 25, np.uint8)
        for cell, s in order:
            if s != storey:
                continue
            t = np.clip((floor[cell, s] - low) / (high - low), 0, 1)
            i, j = cell % COLUMNS * size, (ROWS - 1 - cell // COLUMNS) * size
            image[j:j + size, i:i + size] = 60 + 195 * t, 200 * (1 - abs(2 * t - 1)), 255 * (1 - t)
            for step, spot in ((1, np.s_[j:j + size, i + size - 1]), (COLUMNS, np.s_[j, i:i + size])):
                b = links.get(((cell, s), step))
                image[spot] = image[spot] if b and abs(floor[b] - floor[cell, s]) < ROOM else (255, 255, 0) if b else (255, 255, 255)
        out.append(image)
    Image.fromarray(np.concatenate(out)).save(path)


def main():
    arguments = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    arguments.add_argument('mapdata')
    arguments.add_argument('out', type=Path)
    arguments.add_argument('--picture')
    a = arguments.parse_args()
    faces = triangles(a.mapdata)
    floor = places(columns(faces))
    links = ways(floor, faces)
    seen, sources = reached(floor, links)
    links = {k: b for k, b in links.items() if k[0] in seen and b in seen}
    order = sorted(seen)
    index = {p: n for n, p in enumerate(order)}
    data = struct.pack('<5H4f', MAGIC, COLUMNS, ROWS, len(order), len(sources), CELL, X, Z, LOWEST)
    for p in order:
        right, down = (index[links[p, step]] if (p, step) in links else NONE for step in (1, COLUMNS))
        data += struct.pack('<4H', p[0] | p[1] << 15, round((floor[p] - LOWEST) * 1000), right, down)
    data += struct.pack(f'<{len(sources)}H', *(index[p] for p in sorted(sources)))
    a.out.write_bytes(data)
    falls = sum(abs(floor[a] - floor[b]) > ROOM for (a, _), b in links.items())
    print(f'{len(order)} places ({sum(p[1] for p in order)} in the hall), {len(links)} ways, {falls} falls, '
          f'{len(sources)} sources, {len(data)} bytes')
    if a.picture:
        picture(a.picture, order, floor, links)


if __name__ == '__main__':
    main()
