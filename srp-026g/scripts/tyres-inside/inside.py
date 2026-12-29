"""inside.py: the inside of a tyre, modelled: a round hole with a bead round it, and under the bead the hollow that is open to
the middle (../../docs/notes/tyres-inside.md).

The tyres of props/cover are closed bodies whose inside was two straight cones from the holes to the middle of the tread.
`remodel` takes those away and puts a turned shape there. The outside stays as it is, but for the holes' edges: between two
corners of an edge comes a third, on the circle through them and on the sidewall's own surface, so the hole is round.
"""
from collections import Counter, defaultdict
from dataclasses import dataclass
import math
import struct

import numpy as np

# The strip of the texture for the insides (pixels of 1024): the bead's part of the rubber, then the hollow's; and round the tyre.
# Not the strip's own edge, which is drawn as a bead: it is dark, and the bead read as a black ring.
BEAD_U = 506 / 1024, 516 / 1024
RUBBER_U = 516 / 1024, 563 / 1024
AROUND_V = 146 / 1024, 510 / 1024


@dataclass(frozen=True)
class Shape:
    """The cut of one side's inside, from the hole's edge to the tread's shoulder: (outward from the axis, toward the side),
    metres from the edge of a hole of the radius `hole`. The bead's rings have twice the hole's corners, the hollow's its own number."""
    hole: float
    bead: tuple
    hollow: tuple


def unit(v):
    return v / np.linalg.norm(v, axis=-1, keepdims=True)


def basis(mesh, i):
    """A vertex's normal, tangent and binormal: bytes z, y, x at 12, 16 and 20."""
    raw = mesh.vertices[i]
    return np.array([[raw[at + 2], raw[at + 1], raw[at]] for at in (12, 16, 20)]) / 127.5 - 1


def add(mesh, place, frame, uv):
    """A new vertex (28 bytes, docs/notes/renderer-026g.md "Vertex layouts"); its number."""
    raw = struct.pack('<3f', *place)
    for vector, last in zip(unit(np.asarray(frame)), (127, 255, 255)):
        x, y, z = (int(round((part + 1) * 127.5)) for part in vector)
        raw += bytes((z, y, x, last))
    mesh.vertices.append(bytearray(raw + struct.pack('<2e', *uv)))
    return len(mesh.vertices) - 1


def is_inside(mesh, triangle):
    """Whether a triangle takes its colour from the strip for the insides."""
    return all(0.49 < u % 1 < 0.555 and 0.13 < v < 0.51 for u, v in map(mesh.uv, triangle))


def turns(triangle):
    a, b, c = triangle
    return (a, b, c), (b, c, a), (c, a, b)


def holes(mesh, inside):
    """The edges where the inside meets the outside: loops of places."""
    count = Counter(frozenset(map(mesh.place, (a, b))) for t in inside for a, b, _ in turns(t))
    beside = defaultdict(list)
    for a, b in (edge for edge, uses in count.items() if uses == 1):
        beside[a].append(b)
        beside[b].append(a)
    assert all(len(ends) == 2 for ends in beside.values()), 'a hole whose edge is no loop'
    loops, left = [], set(beside)
    while left:
        loop = [min(left)]
        while (step := next((b for b in beside[loop[-1]] if b in left and b not in loop), None)) is not None:
            loop.append(step)
        left -= set(loop)
        loops.append(np.array(loop))
    return loops


def rounded(mesh, outside, loop, middle):
    """The hole's edge with twice its corners, as (place, normal of the sidewall there); its triangles of the outside are cut
    to it. `loop`: its corners in order."""
    radius = np.linalg.norm(loop - middle, axis=1).mean()
    edge = []
    for p, q in zip(loop, np.roll(loop, -1, 0)):
        whole, a, b, c = next((t, *turn) for t in outside for turn in turns(t)
                              if {mesh.place(turn[0]), mesh.place(turn[1])} == {tuple(p), tuple(q)})
        corners = np.array([mesh.place(i) for i in (a, b, c)])
        # From the edge's middle toward the triangle's far corner, where the circle is.
        low, high = 0.0, 1.0
        for _ in range(50):
            share = (low + high) / 2
            inside = np.linalg.norm(np.array([(1 - share) / 2, (1 - share) / 2, share]) @ corners - middle) < radius
            low, high = (share, high) if inside else (low, share)
        weights = np.array([(1 - low) / 2, (1 - low) / 2, low])
        frame = sum(w * basis(mesh, i) for w, i in zip(weights, (a, b, c)))
        new = add(mesh, weights @ corners, frame, weights @ np.array([mesh.uv(i) for i in (a, b, c)]))
        outside.remove(whole)
        outside += [(a, new, c), (new, b, c)]
        first = a if mesh.place(a) == tuple(p) else b
        edge += [(p, basis(mesh, first)[0]), (np.array(mesh.place(new)), basis(mesh, new)[0])]
    return edge


def sheet(mesh, rings, us):
    """The triangles between rings of (place, normal), each ring n or 2 n round and with its u. The texture goes round there and
    back, so that it meets itself."""
    n = min(map(len, rings))
    made = []
    for first, last, (v0, v1) in ((0, (n + 1) // 2, AROUND_V), ((n + 1) // 2, n, AROUND_V[::-1])):
        rows = []
        for ring, u in zip(rings, us):
            many = len(ring) // n
            rows.append([(*ring[k % len(ring)], (u, v0 + (v1 - v0) * (k / many - first) / (last - first)))
                         for k in range(first * many, last * many + 1)])
        start, points = [], []
        for row in rows:
            start.append(len(points))
            points += row
        faces = []
        for at, (near, far) in enumerate(zip(rows, rows[1:])):
            (few, f), (many, m) = sorted(((near, start[at]), (far, start[at + 1])), key=lambda side: len(side[0]))
            for k in range(len(few) - 1):
                if len(many) > len(few):
                    faces += [(f + k, m + 2 * k, m + 2 * k + 1), (f + k, m + 2 * k + 1, f + k + 1), (f + k + 1, m + 2 * k + 1, m + 2 * k + 2)]
                else:
                    faces += [(f + k, m + k, m + k + 1), (f + k, m + k + 1, f + k + 1)]
        places, normals, uvs = (np.array([p[k] for p in points], float) for k in range(3))
        tangents = np.zeros((len(points), 2, 3))
        for at, (a, b, c) in enumerate(faces):
            e, g = places[b] - places[a], places[c] - places[a]
            if np.cross(e, g) @ (normals[a] + normals[b] + normals[c]) < 0:
                b, c, e, g = c, b, g, e
                faces[at] = a, b, c
            (du, dv), (eu, ev) = uvs[b] - uvs[a], uvs[c] - uvs[a]
            size = du * ev - eu * dv
            tangents[[a, b, c]] += np.array([e * ev - g * dv, g * du - e * eu]) * np.sign(size)
        numbers = []
        for place, normal, uv, (t, b) in zip(places, normals, uvs, tangents):
            normal = unit(normal)
            t = unit(t - normal * (t @ normal))
            b = b - normal * (b @ normal)
            numbers.append(add(mesh, place, (normal, t, b - t * (b @ t)), uv))
        made += [tuple(numbers[i] for i in face) for face in faces]
    return made


def remodel(mesh, triangles, shape):
    """One tyre's triangles with the new inside; `mesh` (closed-seams' Mesh) gets the new vertices."""
    inside = [t for t in triangles if is_inside(mesh, t)]
    outside = [t for t in triangles if not is_inside(mesh, t)]
    loops = holes(mesh, inside)
    assert len(loops) == 2 and len(loops[0]) == len(loops[1]), f'holes of {[len(loop) for loop in loops]} corners'
    middles = [loop.mean(0) for loop in loops]
    axis, centre = unit(middles[0] - middles[1]), (middles[0] + middles[1]) / 2
    across = unit(np.cross(axis, np.eye(3)[np.argmin(abs(axis))]))

    def turn(place, middle):
        return math.atan2((place - middle) @ np.cross(axis, across), (place - middle) @ across) % (2 * math.pi)
    # Both edges start at the same corner and go the same way round.
    first = turn(loops[0][0], middles[0]) - math.pi / len(loops[0])
    edges = []
    for loop, middle in zip(loops, middles):
        order = sorted(range(len(loop)), key=lambda k: (turn(loop[k], middle) - first) % (2 * math.pi))
        edges.append(rounded(mesh, outside, loop[order], middle))
    size = np.mean([np.linalg.norm(loop - middle, axis=1).mean() for loop, middle in zip(loops, middles)]) / shape.hole
    made, shoulders = [], []
    for edge, side in zip(edges, (axis, -axis)):
        cut = np.array([(0.0, 0.0), *shape.bead, *shape.hollow])
        # The way from ring to ring; after the last straight on to the other side.
        ways = unit(np.concatenate([np.diff(cut, axis=0), [(0.0, -1.0)]]))
        rings = [edge]
        for at in range(1, len(cut)):
            out_, up = unit(ways[at - 1] + ways[at]) @ np.array([[0, -1], [1, 0]])   # turned to face the hollow
            ring = []
            for place, _ in edge if at <= len(shape.bead) else edge[::2]:
                outward = unit(place - centre - axis * ((place - centre) @ axis))
                ring.append((place + size * (outward * cut[at][0] + side * cut[at][1]), outward * out_ + side * up))
            rings.append(ring)
        far = np.concatenate([[0], np.cumsum(np.linalg.norm(np.diff(cut, axis=0), axis=1))])
        last = len(shape.bead)
        made += sheet(mesh, rings[:last + 1], np.interp(far[:last + 1], (0, far[last]), BEAD_U))
        made += sheet(mesh, rings[last:], np.interp(far[last:], (far[last], far[-1]), RUBBER_U))
        shoulders.append(rings[-1])
    return outside + made + sheet(mesh, shoulders, RUBBER_U[::-1])
