"""Write native 0.26g static meshes. Coordinates in metres, y up."""

from collections import defaultdict
import math
from pathlib import Path
import struct
import sys

from structure import BOARDS, OAK
from wood import OAK_TYPES, cut_uv, grain

# Use the binary config reader/writer of the other lobby model builder.
sys.path.insert(0, str(Path(__file__).resolve().parents[1] / 'lobby-bulb'))
from make_pack import bounds, get, mesh, parse, put, serialize


def field(value):
    if isinstance(value, bool):
        return 0, int(value)
    if isinstance(value, int):
        return 1, value
    if isinstance(value, float):
        return 2, struct.unpack('<I', struct.pack('<f', value))[0]
    if isinstance(value, dict):
        return 3, [(k, field(v)) for k, v in value.items()]
    if isinstance(value, str):
        return 5, value
    # Config vector tags 6, 7 and 8 encode float2, float3 and float4.
    if isinstance(value, (tuple, list)) and len(value) in (2, 3, 4):
        return 4 + len(value), list(value)
    raise TypeError(f'Unsupported binary config value {value!r}')


def set_fields(tree, **items):
    for k, v in items.items():
        put(tree, k, field(v))
    return tree


def add(a, b):
    return tuple(x + y for x, y in zip(a, b))


def sub(a, b):
    return tuple(x - y for x, y in zip(a, b))


def mul(a, f):
    return tuple(x * f for x in a)


def unit(a):
    return mul(a, 1 / math.hypot(*a))


def cross(a, b):
    x, y, z = a
    u, v, w = b
    return y * w - z * v, z * u - x * w, x * v - y * u


def basis(v, alpha):
    # The static vertex layout stores each unit vector in BGRA order.
    return bytes([int(min(255, max(0, (c + 1) * 127.5))) for c in reversed(v)] + [alpha])


def measure(tree, points):
    low, high = bounds(points)
    put(tree, 'bounding_box/min', field(low))
    put(tree, 'bounding_box/max', field(high))
    return mul(add(low, high), 0.5)


LAMP = 'models/props/light/lamp.model/'
SURFACE = LAMP + 'render/lamp_lights_s/export_properties'


class Surface:
    def __init__(self):
        self.vertices = bytearray()
        self.indices = []
        self.points = []

    def face(self, corners, uv, normals=None):
        start = len(self.points)
        a, b = sub(corners[1], corners[0]), sub(corners[-1], corners[0])
        normal = unit(cross(a, b))
        du, dv = sub(uv[1], uv[0]), sub(uv[-1], uv[0])
        sign = 1 if du[0] * dv[1] > du[1] * dv[0] else -1
        tangent = unit(sub(mul(a, sign * dv[1]), mul(b, sign * du[1])))
        bitangent = mul(cross(normal, tangent), sign)
        packed = basis(normal, 127) + basis(tangent, 255) + basis(bitangent, 255)
        for i, (p, st) in enumerate(zip(corners, uv, strict=True)):
            if normals is not None:
                # Project the UV tangent into each vertex's shading plane.
                n = unit(normals[i])
                b = unit(cross(n, tangent))
                packed = basis(n, 127) + basis(cross(b, n), 255) + basis(mul(b, sign), 255)
            self.vertices += struct.pack('<3f12s2e', *p, packed, *st)
            self.points.append(p)
        for i in range(2, len(corners)):
            self.indices.extend([start, start + i - 1, start + i])

    def binary(self):
        n = len(self.points)
        assert 0 < n <= 65535
        m = len(self.indices)
        result = (
            struct.pack('<III', 3, 4 + 28 * n, n)
            + self.vertices
            + struct.pack('<III', 4, 4 + 2 * m, m)
            + struct.pack(f'<{m}H', *self.indices)
        )
        assert mesh(result)[1] == self.indices
        return result


class Model:
    def __init__(self):
        self.surfaces = defaultdict(list)

    def face(self, material, corners, uv=None, tile=1.0, offset=(0, 0), *, normals=None):
        pieces = self.surfaces[material]
        if not pieces or len(pieces[-1].points) + len(corners) > 32000:
            pieces.append(Surface())
        if uv is None:
            a = unit(sub(corners[1], corners[0]))
            b = unit(cross(cross(a, sub(corners[-1], corners[0])), a))
            uv = [
                tuple(
                    sum(x * y for x, y in zip(sub(p, corners[0]), axis)) / tile + shift
                    for axis, shift in zip((a, b), offset)
                )
                for p in corners
            ]
        pieces[-1].face(corners, uv, normals)

    def tiled_face(self, material, corners, uv):
        # Keep the short UV edges of small chips distinct in binary16.
        du, dv = map(round, uv[0])
        uv = [(x - du, y - dv) for x, y in uv]
        if len(corners) == 4:
            # A worn corner can fold past a quad's shared face normal.
            # Split those two planes so each gets its own normal.
            a, b, c, d = corners

            def normal(p, q):
                return unit(cross(sub(p, a), sub(q, a)))

            shared = normal(b, d)
            if max(math.dist(shared, normal(b, c)), math.dist(shared, normal(c, d))) > 0.4:
                self.face(material, [a, b, c], uv=uv[:3])
                self.face(material, [a, c, d], uv=[uv[0], uv[2], uv[3]])
                return
        self.face(material, corners, uv=uv)

    def beam(self, material, start, end, width, height=None, tile=1.65, offset=(0, 0)):
        # Run the grain along the timber even on the sloping roof.
        axis = unit(sub(end, start))
        right = unit(cross(axis, (0, 1, 0) if abs(axis[1]) < 0.99 else (0, 0, 1)))
        up = cross(axis, right)
        ring = [
            add(mul(right, x * width / 2), mul(up, y * (height or width) / 2))
            for x, y in [(1, 1), (-1, 1), (-1, -1), (1, -1)]
        ]
        a, b = [[add(p, v) for v in ring] for p in (start, end)]
        sides = [[a[k], b[k], b[k - 1], a[k - 1]] for k in range(4)]
        if material not in (*OAK_TYPES, 'level/chapel/deck', BOARDS):
            self.face(material, a[::-1], tile=tile)
            self.face(material, b, tile=tile)
            for quad in sides:
                self.face(material, quad, tile=tile, offset=offset)
            return

        # Map each shaft to one strip of long grain. The cross-sections
        # are a separate part of the oak atlas, with no repeating seams.
        row = int(offset[0] * 251) + round(offset[1] * 1024)
        scale = max(0.16, width, height or width)
        uv = [
            cut_uv(row, 0.5 + x * width / scale, 0.5 + y * (height or width) / scale)
            for x, y in ((0.5, 0.5), (-0.5, 0.5), (-0.5, -0.5), (0.5, -0.5))
        ]
        cap = material if material in OAK_TYPES else OAK
        self.face(cap, a[::-1], uv=uv[::-1])
        self.face(cap, b, uv=uv)
        length = math.dist(start, end)
        for k, quad in enumerate(sides):
            lo, hi, repeat = grain(material, row + 3 * k, math.dist(quad[0], quad[-1]))
            u = (offset[0] + k * 0.27) % 1
            v = u + length / repeat
            uv = [(u, lo), (v, lo), (v, hi), (u, hi)]
            if material == BOARDS:
                # The planks on this atlas run along V.
                uv = [(t, s) for s, t in uv]
            self.face(material, quad, uv=uv)

    def write(self, inputs, files, name):
        dest = f'models/{name}.model/'
        surfaces = {}
        all_points = []
        for material, parts in self.surfaces.items():
            for surface in parts:
                label = f'chapel_{len(surfaces):02d}'
                surfaces[label] = dict(material_name=material, used_in_portals=False)
                base = dest + 'render/' + label + '/'
                files[base + 'converted_model'] = surface.binary()
                properties = parse(inputs[SURFACE])
                points = surface.points
                center = measure(properties, points)
                radius = max(math.dist(center, p) for p in points)
                set_fields(get(properties, 'bounding_sphere'), center=center, radius=radius)
                n = len(surface.indices)
                set_fields(
                    get(properties, 'source'),
                    indices=n,
                    primitives=n // 3,
                    mesh_name=label,
                    texture_name=material,
                    vertices=len(points),
                )
                files[base + 'export_properties'] = serialize(properties)
                all_points.extend(points)
        settings = parse(inputs[LAMP + 'settings'])
        put(settings, 'lod_hierrarchy/LOD0/surfaces', (4, [field(s) for s in surfaces]))
        put(settings, 'material_settings', field(surfaces))
        files[dest + 'settings'] = serialize(settings)
        props = parse(inputs[LAMP + 'render/export_properties'])
        measure(props, all_points)
        files[dest + 'render/export_properties'] = serialize(props)
        print(name, len(surfaces), 'surfaces,', len(all_points), 'vertices')
