"""The handle of the missions' door leaves: an old iron bracket on each face, drawn as part of the leaf's own model, so it
turns with the leaf (docs/notes/mission_maps.md). Both door packs use it (scripts/courier-door, scripts/church-door).

A bracket is a round bar that stands upright before the leaf, bent back into it at its two ends, on two small plates with
a rivet above and below. It is drawn only: the leaf's solid box stays as it is.

The man's motions that draw a leaf are made for exactly this place, the same for every leaf:
    the bar's axis  INSET from the leaf's free edge, as the mission's door row measures it,
                    OUT from the leaf's middle plane (on either face),
                    from HIGH - HALF to HIGH + HALF above the floor under the door.
"""
import importlib.util
import math
import struct
from pathlib import Path
from typing import NamedTuple

import numpy as np

HERE = Path(__file__).resolve().parent
_spec = importlib.util.spec_from_file_location('lobby_bulb_pack', HERE.parent / 'lobby-bulb/make_pack.py')
config = importlib.util.module_from_spec(_spec)   # for its reader and writer of the game's binary configs
_spec.loader.exec_module(config)

INSET = 0.12   # the bar's axis from the free edge
OUT = 0.090    # and from the leaf's middle plane: 5.5 cm before a face of a 7 cm leaf
HIGH = 0.97    # the bar's middle above the floor: higher, a man who pushes a shut leaf runs his forearm into it
HALF = 0.08    # from the middle to the legs' axes
ROD = 0.010    # the bar's radius
BEND = 0.022   # the radius of its two bends

PLATE_WIDE, PLATE_HIGH = 0.040, 0.056
PLATE_THICK, PLATE_SUNK = 0.004, 0.002
RIVET, RIVET_THICK, RIVET_FROM_LEG = 0.009, 0.003, 0.019
AROUND, IN_A_BEND = 10, 6
TEXTURE_METRES = 0.5   # that one width of the tiled texture covers

SURFACE = 'handle_s'
MATERIAL = 'tiled/metal/metal_rust'   # the game's own rusty iron, on the church among others
VERTEX = 28


class Mesh(NamedTuple):
    """Vertices (place, normal, the ways in which the texture's two places grow, texture places) and triangles."""
    places: list
    normals: list
    tangents: list
    binormals: list
    uvs: list
    triangles: list

    @classmethod
    def empty(cls):
        return cls([], [], [], [], [], [])

    def vertex(self, place, normal, tangent, binormal, uv):
        for into, value in zip(self[:5], (place, normal, tangent, binormal, uv)):
            into.append(np.asarray(value, float))
        return len(self.places) - 1

    def triangle(self, a, b, c):
        """The triangle, turned so that it faces where its corners' normals point."""
        face = np.cross(self.places[b] - self.places[a], self.places[c] - self.places[a])
        if face @ (self.normals[a] + self.normals[b] + self.normals[c]) < 0:
            b, c = c, b
        self.triangles.append((a, b, c))

    def quad(self, a, b, c, d):
        self.triangle(a, b, c)
        self.triangle(a, c, d)


def unit(vector):
    vector = np.asarray(vector, float)
    return vector / np.linalg.norm(vector)


def bar_path(foot_low, foot_high, out, middle):
    """The bar's axis in the plane (out from the leaf, up), from its upper foot to its lower one."""
    top, bottom = middle + HALF, middle - HALF
    points = [(foot_high, top), (out - BEND, top)]
    for k in range(1, IN_A_BEND + 1):
        a = math.pi / 2 * (1 - k / IN_A_BEND)
        points.append((out - BEND + BEND * math.cos(a), top - BEND + BEND * math.sin(a)))
    for k in range(IN_A_BEND + 1):
        a = -math.pi / 2 * k / IN_A_BEND
        points.append((out - BEND + BEND * math.cos(a), bottom + BEND + BEND * math.sin(a)))
    points.append((foot_low, bottom))
    return [np.array((x, y, 0.0)) for x, y in points]


def tube(mesh, path, radius):
    """A round bar along a path that lies in one plane of constant z, its ends left open (the plates hide them)."""
    across = np.array((0.0, 0.0, 1.0))
    rings, along = [], 0.0
    for k, centre in enumerate(path):
        way = unit(path[min(k + 1, len(path) - 1)] - path[max(k - 1, 0)])
        side = unit(np.cross(way, across))
        along += 0.0 if k == 0 else float(np.linalg.norm(centre - path[k - 1]))
        ring = []
        for i in range(AROUND + 1):
            a = 2 * math.pi * i / AROUND
            normal = side * math.cos(a) + across * math.sin(a)
            turning = -side * math.sin(a) + across * math.cos(a)
            uv = (along / TEXTURE_METRES, radius * a / TEXTURE_METRES)
            ring.append(mesh.vertex(centre + normal * radius, normal, way, turning, uv))
        rings.append(ring)
    for one, two in zip(rings, rings[1:]):
        for i in range(AROUND):
            mesh.quad(one[i], two[i], two[i + 1], one[i + 1])


def box(mesh, low, high):
    """A box with flat faces."""
    low, high = np.asarray(low, float), np.asarray(high, float)
    for axis in range(3):
        for end, sign in ((low, -1.0), (high, 1.0)):
            u, v = [a for a in range(3) if a != axis]
            normal, tangent, binormal = np.zeros(3), np.zeros(3), np.zeros(3)
            normal[axis], tangent[u], binormal[v] = sign, 1.0, 1.0
            corners = []
            for du, dv in ((0, 0), (1, 0), (1, 1), (0, 1)):
                place = np.zeros(3)
                place[axis] = end[axis]
                place[u] = (high if du else low)[u]
                place[v] = (high if dv else low)[v]
                corners.append(mesh.vertex(place, normal, tangent, binormal, (place[u] / TEXTURE_METRES,
                                                                              place[v] / TEXTURE_METRES)))
            mesh.quad(*corners)


def bracket(face_low, face_high, middle):
    """One face's handle, its x out from the leaf's middle plane, its z from the bar. `face_low` and `face_high` are how
    far out the leaf's face stands behind the lower and the upper plate."""
    mesh = Mesh.empty()
    tube(mesh, bar_path(face_low, face_high, OUT, middle), ROD)
    for face, leg in ((face_low, middle - HALF), (face_high, middle + HALF)):
        front = face + PLATE_THICK
        box(mesh, (face - PLATE_SUNK, leg - PLATE_HIGH / 2, -PLATE_WIDE / 2),
            (front, leg + PLATE_HIGH / 2, PLATE_WIDE / 2))
        for up in (-RIVET_FROM_LEG, RIVET_FROM_LEG):
            box(mesh, (front - 0.001, leg + up - RIVET / 2, -RIVET / 2), (front + RIVET_THICK, leg + up + RIVET / 2, RIVET / 2))
    return mesh


def face_behind(places, triangles, side, y, z):
    """How far out the leaf's face of `side` (1 or -1, along x) stands at (y, z)."""
    found = []
    for a, b, c in places[triangles]:
        plane = np.array([[b[2] - a[2], c[2] - a[2]], [b[1] - a[1], c[1] - a[1]]])
        if abs(np.linalg.det(plane)) < 1e-9:
            continue
        s, t = np.linalg.solve(plane, [z - a[2], y - a[1]])
        if s >= -1e-6 and t >= -1e-6 and s + t <= 1 + 1e-6:
            found.append(side * (a[0] + s * (b[0] - a[0]) + t * (c[0] - a[0])))
    if not found:
        raise ValueError(f'the leaf has no face at y {y:.3f}, z {z:.3f}')
    return float(max(found))


def mesh_of(data):
    """A surface's places and triangles."""
    _, size, count = struct.unpack_from('<III', data)
    places = np.frombuffer(data, np.uint8, count * VERTEX, 12).reshape(count, VERTEX)[:, :12].copy().view('<f4')
    at = 8 + size
    _, _, indices = struct.unpack_from('<III', data, at)
    return places.astype(float), np.frombuffer(data, '<u2', indices, at + 12).reshape(-1, 3)


def both_faces(leaf, z, floor_at, high_scale):
    """The handles of both faces in the leaf's model: `leaf` its drawn (places, triangles), `z` the bar's place across it,
    `floor_at` the floor's height under it in the model's own metres, `high_scale` by which the game stretches the model
    upwards."""
    places, triangles = leaf
    middle = HIGH
    both = Mesh.empty()
    for side in (1, -1):
        def face(leg):
            """The highest of the face behind the plate on this leg."""
            ys = [floor_at + (middle + leg * HALF + dy) / high_scale for dy in (-PLATE_HIGH / 2, 0.0, PLATE_HIGH / 2)]
            return max(face_behind(places, triangles, side, y, z + dz) for y in ys for dz in (-PLATE_WIDE / 2, PLATE_WIDE / 2))

        one = bracket(face(-1), face(1), middle)
        first = len(both.places)
        turn = np.array((side, 1.0, 1.0))
        for place, normal, tangent, binormal, uv in zip(*one[:5]):
            x, y, across = place * turn
            both.vertex((x, floor_at + y / high_scale, z + across), normal * turn, tangent * turn, binormal * turn, uv)
        for a, b, c in one.triangles:
            both.triangle(first + a, first + b, first + c)
    return both


def converted_model(mesh):
    """The mesh in the game's form of a surface."""
    def vector(value, alpha):
        blue_green_red = np.clip(np.rint((unit(value)[::-1] + 1.0) * 127.5), 0, 255).astype(np.uint8)
        return blue_green_red.tobytes() + bytes([alpha])

    vertices = b''.join(
        struct.pack('<3f', *place) + vector(normal, 127) + vector(tangent, 255) + vector(binormal, 255)
        + struct.pack('<2e', *uv)
        for place, normal, tangent, binormal, uv in zip(*mesh[:5]))
    faces = np.asarray(mesh.triangles, '<u2').tobytes()
    return (struct.pack('<III', 3, 4 + len(vertices), len(mesh.places)) + vertices
            + struct.pack('<III', 4, 4 + len(faces), 3 * len(mesh.triangles)) + faces)


def with_field(tree, name, change):
    """The config's table with `change` asked for the value of its field `name`."""
    kind, fields = tree
    return kind, [(field, change(value) if field == name else value) for field, value in fields]


def with_surface(data, like):
    """A model's settings with the handle's surface in its nearest form, its material row in the form of `like`'s."""
    def materials(table):
        row = dict(table[1])[like]
        row = with_field(row, 'material_name', lambda value: (value[0], MATERIAL))
        return table[0], table[1] + [(SURFACE, row)]

    def levels(table):
        def nearest(level):
            return with_field(level, 'surfaces', lambda names: (names[0], names[1] + [(config.T_STR, SURFACE)]))

        return with_field(table, 'LOD0', nearest)

    tree = config.parse(bytearray(data))
    return config.serialize(with_field(with_field(tree, 'material_settings', materials), 'lod_hierrarchy', levels))


def surface_properties(data, mesh):
    """A surface's export_properties for the handle's mesh, in the form of the leaf's."""
    places = np.array(mesh.places)
    counts = {'vertices': len(places), 'indices': 3 * len(mesh.triangles), 'primitives': len(mesh.triangles)}

    def recounted(source):
        kind, fields = source
        return kind, [(field, (value[0], counts.get(field, value[1]))) for field, value in fields]

    return widened(config.serialize(with_field(config.parse(bytearray(data)), 'source', recounted)), places, keep=False)


def widened(data, places, keep=True):
    """An export_properties file with its box round these places (and round what it held, if `keep`)."""
    def box_of(old):
        kind, fields = old
        was = dict(fields)
        low, high = places.min(axis=0), places.max(axis=0)
        if keep:
            low, high = np.minimum(low, was['min'][1]), np.maximum(high, was['max'][1])
        corners = {'min': low, 'max': high}
        return kind, [(name, (value[0], [float(x) for x in corners[name]])) for name, value in fields]

    return config.serialize(with_field(config.parse(bytearray(data)), 'bounding_box', box_of))


def add(files, model, drawn, arm, floor_at, high_scale=1.0):
    """Gives the leaf's model in `files` its handles. `model` is its folder's path, `drawn` its surface that they stand
    on, `arm` half the width of the leaf as its door's row has it (the model's z is 0 at its middle, the free edge at
    +z)."""
    surface = f'{model}render/{drawn}/'
    mesh = both_faces(mesh_of(files[surface + 'converted_model']), arm - INSET, floor_at, high_scale)
    handle = f'{model}render/{SURFACE}/'
    files[handle + 'converted_model'] = converted_model(mesh)
    files[handle + 'export_properties'] = surface_properties(files[surface + 'export_properties'], mesh)
    files[model + 'render/export_properties'] = widened(files[model + 'render/export_properties'], np.array(mesh.places))
    files[model + 'settings'] = with_surface(files[model + 'settings'], drawn)
