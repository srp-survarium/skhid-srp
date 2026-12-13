"""Place retail zones on earlier layouts using common collision landmarks and surviving interiors."""
from collections import Counter, defaultdict
from copy import deepcopy
import re

import numpy as np



def library(obj):
    return obj.get('model_name', obj.get('lib_name')).removeprefix('resources/').split('#')[0]


def landmarks(project):
    grouped = defaultdict(list)
    for o in project['collision_objects']:
        name = re.sub(r'^models/ported/v[0-9]+[a-z]/', 'models/', library(o))
        if not name.endswith('.model/collision'):
            continue
        key = (name, *(round(x, 2) for x in (*o['rotation'], *o['scale'])))
        grouped[key].append(o['position'])
    return grouped


def translation(reference, target):
    """Vote on translations of like-oriented, like-scaled instances of the same model."""
    original, placed = landmarks(reference), landmarks(target)
    votes = Counter()
    deltas = defaultdict(list)
    for key in original.keys() & placed.keys():
        # Ambiguous repeated props may agree by chance. Give each library/transform
        # only one vote for each candidate translation.
        shifts = set()
        for here in placed[key]:
            for there in original[key]:
                shift = tuple(round(h-t, 3) for h, t in zip(here, there))
                bucket = tuple(round(x, 1) for x in shift)
                shifts.add(bucket)
                deltas[bucket].append(shift)
        votes.update(shifts)
    top = votes.most_common(2)
    if not top or top[0][1] < 3 or (len(top) > 1 and top[1][1] == top[0][1]):
        raise ValueError(f'no unique coordinate alignment: {top}')
    return np.median(deltas[top[0][0]], axis=0).round(3), top[0][1]


class Surfaces:
    """Vertical-ray footprints of structural triangles, with barycentric heights."""
    def __init__(self, triangles):
        a, b, c = triangles.transpose(1, 0, 2)
        u, v = b - a, c - a
        normals = np.cross(u, v)
        # Exclude walls; 0.26g uses this slope for walkable floors.
        keep = abs(normals[:, 1]) > 0.57358 * np.linalg.norm(normals, axis=1)
        self.a, self.u, self.v = a[keep], u[keep], v[keep]
        self.det = -normals[keep, 1]
        self.lo, self.hi = triangles[keep].min(axis=1), triangles[keep].max(axis=1)

    def heights(self, x, z):
        hits = ((self.lo[:, 0] <= x) & (x <= self.hi[:, 0]) &
                (self.lo[:, 2] <= z) & (z <= self.hi[:, 2]))
        a, u, v, det = self.a[hits], self.u[hits], self.v[hits], self.det[hits]
        dx, dz = x - a[:, 0], z - a[:, 2]
        s = (dx * v[:, 2] - dz * v[:, 0]) / det
        t = (u[:, 0] * dz - u[:, 2] * dx) / det
        inside = (s >= 0) & (t >= 0) & (s + t <= 1)
        return (a[:, 1] + s * u[:, 1] + t * v[:, 1])[inside]

    def encloses(self, mesh):
        # Five points within the oriented footprint avoid a single wall, beam or
        # hole deciding whether the room still exists on an older layout.
        centre = np.array([mesh[k] for k in ('x', 'y', 'z')])
        rows = np.array([[mesh[f'r{i}{j}'] for j in range(3)] for i in range(3)])
        half = np.array([mesh[k] for k in ('hx', 'hy', 'hz')])
        bottom, top = centre[1] + np.array([-1, 1]) * (half @ np.abs(rows[:, 1]))
        votes = 0
        for sx, sz in [(0, 0), (-.5, -.5), (-.5, .5), (.5, -.5), (.5, .5)]:
            x, _, z = centre + (np.array([sx, 0, sz]) * half) @ rows
            heights = self.heights(x, z)
            # Rooms often occupy only part of the storey. Accept a structural
            # floor and cover within one native standing body of its volume.
            nearby = heights[(heights >= bottom - 1.8) & (heights <= top + 1.8)]
            if len(nearby) and nearby.max() - nearby.min() >= 1.8:
                votes += 1
        return votes >= 3


def earlier_layout(value, reference, target, triangles):
    delta, anchors = translation(reference, target)
    surfaces = Surfaces(np.fromfile(triangles, dtype="<f4").reshape(-1, 3, 3))
    placed = deepcopy(value)
    removed = 0
    for env in placed['environments'].values():
        for key, mesh in list(env['meshes'].items()):
            for axis, offset in zip(('x', 'y', 'z'), delta):
                mesh[axis] = round(mesh[axis] + float(offset), 4)
            if 'outdoor' not in env['room'] and not surfaces.encloses(mesh):
                del env['meshes'][key]
                removed += 1
    placed['environments'] = {k: v for k, v in placed['environments'].items() if v['meshes']}
    return placed, delta.tolist(), anchors, removed
