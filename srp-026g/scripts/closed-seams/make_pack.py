#!/usr/bin/env python3
"""make_pack.py: the content pack closed-seams: a roof whose sheets its makers left centimetres apart,
closed in the meshes themselves (docs/notes/closed-seams.md).

usage: python3 -I make_pack.py --files <folder> --out <packs folder>/closed-seams-<version> [--moved <list>]

--files  a folder with the stock files of SOURCES at their paths (srp-game-data get --out).
--out    the new pack's folder: pack.json and files/. Never builds a release patch.
--moved  a list of every vertex moved: from, to, how far, its texture coordinate before and after.

level/07/storage (Vector Laboratory's store hall): its flat roof is separate metal sheets and the skylights
between them, all at one height, with slots of 3 to 81 mm where they meet. Of both levels of detail:

- every border of a sheet at a slot moves onto one line: the skylight's own border where there is one, else
  the middle of the slot. The metal's texture goes on over the added strip; where it would go past the tile's
  end into its torn, see-through rim, the border keeps to the solid side.
- where a corner of one piece lies on another's border, that border gets a vertex there: two triangles then
  share every edge exactly, and no pixel falls between them.

The great holes of the roof, its rust holes and the broken panes stay as they are. The collision is not touched.
"""
import argparse
import hashlib
import importlib.util
import json
from pathlib import Path
import struct
import sys

HELPER = Path(__file__).resolve().parents[1] / 'lobby-bulb/make_pack.py'
spec = importlib.util.spec_from_file_location('bulb_mesh', HELPER)
tools = importlib.util.module_from_spec(spec)
spec.loader.exec_module(tools)

PACK_ID, VERSION = 'closed-seams', '1'
STOCK_DB = 'c74078be702d17113b9ca23f59aa2b0087238481e7f01fb793620d51d875492c'
RENDER = 'models/level/07/storage.model/render/'
METAL, WINDOWS = 'metal_bare_s', 'windows_factory_s'
SOURCES = {
    RENDER + 'metal_bare_s/converted_model': '7397a8f7abae6ca19d6bc2d4d21232a30bf81ab0a2c78d01f29298dc300974a9',
    RENDER + 'metal_bare_s/export_properties': '818cb62708ba8c9d17bd780f906513810ce71f76ddfc98e6df790840f2ad4e04',
    RENDER + 'windows_factory_s/converted_model': 'f939ca78c89be1a0506d1c9a29217d679f4c413eb0816a66f81bd3cf6357b7be',
    RENDER + 'windows_factory_s/export_properties': '9ff0ab98e6cc23e2ab53cc65c43009952d24df23238a0b52f24c203dda5917db',
    RENDER + 'lod1_metal_bare_s/converted_model': 'a417b3bf99c2762b04ef56ea3e68ea6df3d38d4281513ba4555fbe9af7ea0d97',
    RENDER + 'lod1_metal_bare_s/export_properties': 'feb1b21cd4de7872a56530db35f3ff1a238dab1fd7515af305401bad633fafb2',
    RENDER + 'lod1_windows_factory_s/converted_model': '3027d82d0696f713b2b4788a2d3d86e74196f90860a716fd6713da46d4e62a8e',
    RENDER + 'lod1_windows_factory_s/export_properties': 'fbdc6bd83a0060cc8ef48c596ad82ab24bfd3874285c153fe4e0072328ddc1ca',
}


def f32(value):
    return struct.unpack('<f', struct.pack('<f', value))[0]


# The roof's height; the lines across it (x) that the sheets of one row end on; the lines along it (z) between the
# rows. A skylight's border as the stock mesh has it, else the middle of the slot between two sheets.
HEIGHT = f32(28.035728)
SKYLIGHTS_X = [f32(v) for v in (27.184927, 33.220070, 36.369232, 42.490772, 45.631535, 51.753075, 36.381725, 42.484344)]
BETWEEN = [(36.328518 + 36.354225) / 2, (42.510830 + 42.541149) / 2, (48.697754 + 48.739845) / 2]
ROWS = {
    'A': BETWEEN,
    'B': [33.220070, 36.369232, 42.490772, 45.631535, 51.753075],
    'C': [(33.275517 + 33.296844) / 2, (39.416759 + 39.452259) / 2, (45.556290 + 45.577618) / 2, 51.753075],
    'D': [33.220070, 36.381725, 42.484344, 45.631535, 51.753075],
    'E': [BETWEEN[0], BETWEEN[1], (48.697754 + 48.678272) / 2],
    'F': [51.753075],
}
FIRST, SECOND, THIRD, FOURTH, FOURTH_MIDDLE = LINES_Z = [f32(v) for v in (12.126780, 15.778145, 22.051058, 25.567011, 25.530092)]
# No slot of this roof is wider (the widest, 73.6 mm, is at the skylight's end x 45.63), no piece of it as narrow.
WIDEST = 0.08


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

    def place(self, i):
        return struct.unpack_from('<3f', self.vertices[i])

    def uv(self, i):
        return struct.unpack_from('<2e', self.vertices[i], 24)

    def roof(self):
        """The triangles of the roof and its skylights."""
        inside = lambda c: 27.9 < c[1] < 28.7 and 26 < c[0] < 56 and 5 < c[2] < 33
        return [t for t in self.triangles if all(inside(self.place(i)) for i in t)]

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
    line = min(lines, key=lambda one: abs(one - value))
    return line if abs(line - value) <= reach else value


def row(xs, zs):
    if min(zs) > 12 and max(zs) > 15.9 and min(xs) > 51.7:
        return 'F'
    middle = (min(zs) + max(zs)) / 2
    return next(name for name, end in zip('ABCDE', (12.13, 15.79, 22.03, 25.56, 99)) if middle < end)


def close_sheets(mesh, moved):
    """Every sheet's borders onto the lines, its texture going on."""
    above = list(range(len(mesh.vertices)))

    def root(i):
        while above[i] != i:
            i = above[i]
        return i
    for a, b, c in mesh.triangles:
        above[root(a)] = root(b)
        above[root(b)] = root(c)
    sheets = {}
    for i in range(len(mesh.vertices)):
        sheets.setdefault(root(i), []).append(i)
    place = [mesh.place(i) for i in range(len(mesh.vertices))]
    uvs = [mesh.uv(i) for i in range(len(mesh.vertices))]

    def area(t):
        a, b, c = (place[i] for i in t)
        return (b[0] - a[0]) * (c[2] - a[2]) - (c[0] - a[0]) * (b[2] - a[2])
    for sheet in sheets.values():
        if any(abs(place[i][1] - HEIGHT) > 0.001 for i in sheet):
            continue   # a skylight's upright end
        xs, zs = [place[i][0] for i in sheet], [place[i][2] for i in sheet]
        name = row(xs, zs)
        fourth = FOURTH_MIDDLE if name == 'E' and 36.35 < min(xs) and max(xs) < 43 else FOURTH
        for i in sheet:
            x, y, z = place[i]
            to = f32(nearest(x, ROWS[name], WIDEST)), y, f32(nearest(z, (FIRST, SECOND, THIRD, fourth), WIDEST))
            if to == place[i]:
                continue
            a, b, c = max((t for t in mesh.triangles if i in t), key=lambda t: abs(area(t)))
            dx, dz = to[0] - x, to[2] - z
            along = (dx * (place[c][2] - place[a][2]) - dz * (place[c][0] - place[a][0])) / area((a, b, c))
            across = ((place[b][0] - place[a][0]) * dz - (place[b][2] - place[a][2]) * dx) / area((a, b, c))
            uv = [uvs[i][k] + along * (uvs[b][k] - uvs[a][k]) + across * (uvs[c][k] - uvs[a][k]) for k in (0, 1)]
            # The texture's rows before v = n and n + 1/2 are torn: a sheet that begins there stays a texel of the
            # 256-texel level (the one read at the hall's distances) off them.
            torn = round(uvs[i][1] * 2) / 2
            if abs(uvs[i][1] - torn) < 0.01 and sum(uvs[k][1] for k in sheet) / len(sheet) > torn:
                uv[1] = max(uv[1], torn + 1 / 256)
            struct.pack_into('<3f', mesh.vertices[i], 0, *to)
            struct.pack_into('<2e', mesh.vertices[i], 24, *uv)
            moved.append((i, name, place[i], to, uvs[i], mesh.uv(i)))


def share_edges(meshes):
    """One place for what lies on a line, and a vertex on every border where another piece's corner meets it."""
    corners = set()
    for mesh in meshes:
        for i in {i for t in mesh.roof() for i in t}:
            x, y, z = mesh.place(i)
            if abs(y - HEIGHT) < 0.001:
                at = nearest(x, SKYLIGHTS_X, 0.0006), HEIGHT, nearest(z, LINES_Z, 0.0006)
                struct.pack_into('<3f', mesh.vertices[i], 0, *at)
                corners.add(at)
    for mesh in meshes:
        roof, made, out = set(mesh.roof()), {}, []
        for t in mesh.triangles:
            ring = []
            for a, b in zip(t, t[1:] + t[:1]):
                ring.append(a)
                if t in roof:
                    ring += [vertex(mesh, made, a, b, share, corner) for share, corner in between(mesh, a, b, corners)]
            out += ears(mesh, ring)
        mesh.triangles = out


def between(mesh, a, b, corners):
    a, b = mesh.place(a), mesh.place(b)
    if a[1] != HEIGHT or b[1] != HEIGHT:
        return []
    for along, over in ((0, 2), (2, 0)):
        if a[over] == b[over]:
            low, high = sorted((a[along], b[along]))
            return sorted(((c[along] - a[along]) / (b[along] - a[along]), c) for c in corners
                          if c[over] == a[over] and low < c[along] < high)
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


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument('--files', type=Path, required=True)
    ap.add_argument('--out', type=Path, required=True)
    ap.add_argument('--moved', type=Path)
    args = ap.parse_args()
    stock = {}
    for path, digest in SOURCES.items():
        stock[path] = (args.files / path).read_bytes()
        if hashlib.sha256(stock[path]).hexdigest() != digest:
            sys.exit(f'{path}: not the stock file')
    files, lines = {}, []
    for level in ('', 'lod1_'):
        meshes = {name: Mesh(stock[f'{RENDER}{level}{name}/converted_model']) for name in (METAL, WINDOWS)}
        moved = []
        close_sheets(meshes[METAL], moved)
        share_edges(meshes.values())
        for name, mesh in meshes.items():
            path = f'{RENDER}{level}{name}/'
            props = tools.parse(bytearray(stock[path + 'export_properties']))
            assert (tools.get(props, 'source/vertices')[1], tools.get(props, 'source/primitives')[1]) == mesh.stock, path
            tools.put(props, 'source/vertices', (tools.T_INT, len(mesh.vertices)))
            tools.put(props, 'source/primitives', (tools.T_INT, len(mesh.triangles)))
            files[path + 'converted_model'] = mesh.blob()
            files[path + 'export_properties'] = tools.serialize(props)
            print(f'{level}{name}: {mesh.stock[1]} -> {len(mesh.triangles)} triangles, {mesh.stock[0]} -> {len(mesh.vertices)} vertices')
        far = [((q[0] - p[0]) ** 2 + (q[2] - p[2]) ** 2) ** .5 * 1000 for _, _, p, q, _, _ in moved]
        print(f'{level}{METAL}: {len(moved)} vertices moved, {min(far):.1f} to {max(far):.1f} mm')
        lines += [f'{level}{METAL}\t{i}\trow {name}\t{p[0]:.4f} {p[2]:.4f}\t{q[0]:.4f} {q[2]:.4f}\t{mm:.1f} mm\tuv {u[0]:.4f} {u[1]:.4f}\t{v[0]:.4f} {v[1]:.4f}'
                  for (i, name, p, q, u, v), mm in zip(moved, far)]
    for path, data in files.items():
        out = args.out / 'files' / path
        out.parent.mkdir(parents=True, exist_ok=True)
        out.write_bytes(data)
    pack = {'format_version': 1, 'id': PACK_ID, 'version': VERSION, 'target_build': '0.26g',
            'description': 'Roofs whose sheets were left centimetres apart, closed in the meshes: level/07/storage (Vector Laboratory). '
                           'Made by srp-026g/scripts/closed-seams/make_pack.py.',
            'base_db_sha256': STOCK_DB,
            'operations': [{'op': 'replace_file', 'path': path, 'base_sha256': SOURCES[path]} for path in sorted(files)]}
    (args.out / 'pack.json').write_text(json.dumps(pack, indent=2) + '\n')
    if args.moved:
        args.moved.write_text('\n'.join(lines) + '\n')


if __name__ == '__main__':
    main()
