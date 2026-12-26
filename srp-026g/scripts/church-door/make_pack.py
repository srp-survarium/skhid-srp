#!/usr/bin/env python3
"""make_pack.py: the content pack of the church's double door on the missions' Rudnya (docs/notes/mission_maps.md).

usage: python3 -I make_pack.py --live <folder> --out <packs folder>/church-door-<version>

--live  the church's files at their game paths, as the packs above this one leave them (`srp-game-data get` with
        --paths, for the paths that `--paths` of this script prints)
--out   the pack's folder (a new one): pack.json and files/, for the manifest's `pack` row (release/content.tsv)

The pack has three models of its own, so no other map changes:
- the church without the old leaf that stands open in its porch: its drawn triangles, its box for bodies and its box for
  bullets, and its copy among the fine shapes;
- two leaves for the porch's doorway, each that old leaf cut to its half of the crooked frame, drawn and solid, with an
  iron handle on each face (../door-handle/handle.py).
Needs numpy.
"""
import argparse
import hashlib
import importlib.util
import json
import struct
import sys
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / 'mission-maps'))
sys.path.insert(0, str(HERE.parent / 'door-handle'))
import church  # noqa: E402
import handle  # noqa: E402

sys.path.append(str(Path(__file__).resolve().parents[3] / 'release'))
import pack_manifest  # noqa: E402

_spec = importlib.util.spec_from_file_location('lobby_bulb_pack', HERE.parent / 'lobby-bulb/make_pack.py')
config = importlib.util.module_from_spec(_spec)   # for its reader and writer of the game's binary configs
_spec.loader.exec_module(config)

PACK_ID, VERSION = 'church-door', '2'
SURFACE, FAR_SURFACE = 'door_s', 'lod1_door_s'  # the church's surfaces that draw its wooden doors, near and far
# The church's surfaces; those of the second list have no far form.
SURFACES = (
    'briks_trash_02_s_moss_vc church_planks_burn_s_vc church_planks_icon_s_vc concrete_column_s '
    'decal_leaking_01_transperency_s decal_leaking_02_transperency_s door_s metal_01_s metal_column_07_s metal_rust_s '
    'stucco_01_burn_s_vc stucco_01_icon_s_vc trash_s vine_leaves_s wood_cut_01_s wood_floor_02_trash_s_vc '
    'wood_floor_03_s_vc wood_planks_02_s_icon_vc wood_planks_09_burn_s_vc wood_planks_09_s wood_planks_10_burn_s_vc '
    'wood_planks_10_moh_s_vc').split()
NEAR_ONLY = 'metal_01_burn_s_vc wood_burn_s wood_cut_01_trash_s_vc wood_planks_02_moss_s_vc'.split()
# The church's folders of solid shapes: the boxes and faces for bodies and for bullets, and the fine faces.
SOLID = ('collision', 'walker_collision')
SOLID_FILES = ('exported_primitives', 'vertices', 'indices', 'face_data')
FINE_FILES = ('vertices', 'indices')
# The old leaf in the church: the box in which it stands alone, and the names of its two solid boxes.
OLD_LEAF = np.array([(-40.72, 22.1, 10.75), (-39.35, 24.9, 11.65)])
OLD_LEAF_BOXES = {'collision': 'box_prim_0001', 'walker_collision': 'box_prim_137'}
OLD_LEAF_TRIANGLES = {SURFACE: 138, FAR_SURFACE: 12}
SIDE_WIDE = 0.05  # m: a vertex of the old leaf so near a side is on that side's edge
VERTEX, VECTORS = 28, (12, 16, 20)  # a vertex' bytes, and where its normal and its two tangents lie


def model_folder(model):
    return f'models/{model}.model/'


def surfaces():
    return SURFACES + NEAR_ONLY + [f'lod1_{name}' for name in SURFACES]


def source_paths():
    paths = ['settings', 'render/export_properties']
    paths += [f'render/{name}/{part}' for name in surfaces() for part in ('export_properties', 'converted_model')]
    paths += [f'{folder}/{part}' for folder in SOLID for part in SOLID_FILES]
    paths += [f'hq_collision/{part}' for part in FINE_FILES]
    return [model_folder(church.CHURCH) + path for path in paths]


def read_mesh(data):
    """A surface's vertices (a row of bytes each) and triangles (three vertex numbers each)."""
    _, size, count = struct.unpack_from('<III', data)
    if (size - 4) // count != VERTEX:
        raise ValueError(f'a vertex has {(size - 4) // count} bytes, not {VERTEX}')
    vertices = np.frombuffer(data, np.uint8, count * VERTEX, 12).reshape(count, VERTEX)
    at = 8 + size
    _, _, indices = struct.unpack_from('<III', data, at)
    return vertices, np.frombuffer(data, '<u2', indices, at + 12).reshape(-1, 3)


def write_mesh(vertices, triangles):
    head = struct.pack('<III', 3, 4 + vertices.size, len(vertices))
    faces = triangles.astype('<u2').tobytes()
    return head + vertices.tobytes() + struct.pack('<III', 4, 4 + len(faces), triangles.size) + faces


def positions(vertices):
    return vertices[:, :12].copy().view('<f4').astype(float)


def parted(vertices, triangles, taken):
    """The mesh of the triangles that `taken` marks, with only the vertices that they use."""
    used, numbers = np.unique(triangles[taken], return_inverse=True)
    return vertices[used], numbers.reshape(-1, 3)


def of_the_old_leaf(corners):
    """Which of these triangles (their corners' places) are the old leaf's."""
    return ((corners >= OLD_LEAF[0]) & (corners <= OLD_LEAF[1])).all(axis=(1, 2))


def old_leaf(vertices, triangles, surface):
    taken = of_the_old_leaf(positions(vertices)[triangles])
    if taken.sum() != OLD_LEAF_TRIANGLES[surface]:
        raise ValueError(f'the old leaf has {taken.sum()} triangles in {surface}, not {OLD_LEAF_TRIANGLES[surface]}')
    return taken


def changed(tree, name, change):
    """The config with `change` asked for the value of its field `name`."""
    kind, fields = tree
    return kind, [(field, change(value) if field == name else value) for field, value in fields]


def counted(data, vertices, triangles):
    """A surface's export_properties with the counts of its mesh."""
    counts = {'vertices': len(vertices), 'indices': triangles.size, 'primitives': len(triangles)}

    def recounted(source):
        kind, fields = source
        return kind, [(field, (value[0], counts.get(field, value[1]))) for field, value in fields]

    return config.serialize(changed(config.parse(bytearray(data)), 'source', recounted))


def boxes(data, choose):
    """A folder's exported_primitives with the list of primitives that `choose` makes of its own."""
    def chosen(primitives):
        return primitives[0], choose(primitives[1])

    return config.serialize(changed(config.parse(bytearray(data)), 'primitives', chosen))


def name_of(primitive):
    return dict(primitive[1])['node_name'][1]


def without_the_box(data, name):
    def others(primitives):
        kept = [primitive for primitive in primitives if name_of(primitive) != name]
        if len(kept) != len(primitives) - 1:
            raise ValueError(f'the church has not one box {name}')
        return kept

    return boxes(data, others)


def fine_without_the_leaf(vertices, indices):
    """The indices of the fine faces without the old leaf's."""
    def block(data):
        kind, size = struct.unpack_from('<II', data)
        return kind, data[8:8 + size]

    _, places = block(vertices)
    kind, numbers = block(indices)
    faces = np.frombuffer(numbers, '<u4').reshape(-1, 3)
    taken = of_the_old_leaf(np.frombuffer(places, '<f4').reshape(-1, 3)[faces].astype(float))
    if taken.sum() != OLD_LEAF_TRIANGLES[SURFACE]:
        raise ValueError(f'the old leaf has {taken.sum()} fine faces, not {OLD_LEAF_TRIANGLES[SURFACE]}')
    kept = faces[~taken].tobytes()
    return struct.pack('<II', kind, len(kept)) + kept


class Flat:
    """The old leaf's own frame: from one side edge to the other, up it, and through it."""

    def __init__(self, vertices, triangles):
        places = positions(vertices)[triangles]
        normals = np.cross(places[:, 1] - places[:, 0], places[:, 2] - places[:, 0])
        front = np.array([0.47, 0.0, 0.88])  # about the way its face looks; its boards give the exact way
        facing = normals @ front / np.linalg.norm(normals, axis=1)
        through = (normals[np.abs(facing) > 0.9] * np.sign(facing[np.abs(facing) > 0.9])[:, None]).sum(axis=0)
        through /= np.linalg.norm(through)
        across = np.cross((0.0, 1.0, 0.0), through)
        across /= np.linalg.norm(across)
        self.axes = np.array([across, np.cross(through, across), through])  # rows
        inside = positions(vertices)[np.unique(triangles)] @ self.axes.T
        self.low, self.high = inside.min(axis=0), inside.max(axis=0)
        self.sides = [side_edge(inside, inside[:, 0] - self.low[0]), side_edge(inside, self.high[0] - inside[:, 0])]

    def across(self, places):
        """How far across the leaf each place is, from one side edge (0) to the other (1) at its height: the old leaf's
        sides are not straight, and the new leaves' must be."""
        first, second = (np.interp(places[:, 1], heights, where) for heights, where in self.sides)
        return (places[:, 0] - first) / (second - first)


def side_edge(places, inward):
    """The heights and the places across of a side edge: of each height's vertices near that side, the outermost."""
    edge = {}
    for place, far in sorted(zip(places.tolist(), inward.tolist()), key=lambda found: found[1], reverse=True):
        if far < SIDE_WIDE:
            edge[round(place[1], 2)] = place[0]
    heights = sorted(edge)
    return np.array(heights), np.array([edge[height] for height in heights])


def cut_to(jamb, flat, places):
    """Where places of the old leaf's frame go in the model of the jamb's leaf: its sides follow the jamb and the other
    leaf, its top the lintel and its foot the floor."""
    _, up, through = ((places - flat.low) / (flat.high - flat.low)).T
    across = flat.across(places)
    free = church.MEET - jamb.side * church.MEET_GAP / 2
    along = np.full_like(across, jamb.pivot)
    for _ in range(4):  # the jamb leans and the lintel falls, so each depends on the other a little
        floor = np.array([church.broken(jamb.sill, a) for a in along]) + church.CLEAR
        top = np.array([church.broken(church.LINTEL, a) for a in along]) - church.CLEAR
        height = floor + (top - floor) * up
        side = np.array([church.broken(jamb.face, h) for h in height]) + jamb.side * church.CLEAR
        along = side + (free - side) * across
    wide = (along - jamb.pivot) * jamb.side - jamb.width / 2
    # The model's x is the frame's way through, turned about: so the leaf is not mirrored.
    return np.column_stack([-(through - 0.5) * church.THICK, height - church.FOOT, wide])


def leaf_vertices(jamb, flat, vertices):
    """The old leaf's vertices in the model of the jamb's leaf, their normals and tangents turned with them."""
    places = positions(vertices) @ flat.axes.T
    out = vertices.copy()
    out[:, :12] = cut_to(jamb, flat, places).astype('<f4').view(np.uint8)
    step = 1e-4
    slopes = np.stack([(cut_to(jamb, flat, places + d) - cut_to(jamb, flat, places - d)) / (2 * step)
                       for d in step * np.eye(3)], axis=2)  # a matrix each, from the old frame to the model
    for at in VECTORS:
        # bytes of a colour: blue, green, red
        old = vertices[:, at:at + 3][:, ::-1] / 127.5 - 1.0
        inside = old @ flat.axes.T
        by = np.linalg.inv(slopes).transpose(0, 2, 1) if at == VECTORS[0] else slopes
        new = np.einsum('nij,nj->ni', by, inside)
        new /= np.linalg.norm(new, axis=1)[:, None]
        out[:, at:at + 3] = np.clip(np.rint((new[:, ::-1] + 1.0) * 127.5), 0, 255)
    return out


def bounds(data, places):
    """An export_properties file with the box round these places."""
    def box(old):
        kind, fields = old
        corners = {'min': places.min(axis=0), 'max': places.max(axis=0)}
        return kind, [(name, (value[0], tuple(float(x) for x in corners[name]))) for name, value in fields]

    return config.serialize(changed(config.parse(bytearray(data)), 'bounding_box', box))


def solid_box(data, jamb):
    """The leaf's solid shape, one box, in the form of one of the church's: `data` has the same file of the church."""
    half = (church.THICK / 2, church.SIZE_HIGH / 2, jamb.width / 2)
    fields = {'rotation': (0.0, 0.0, 0.0), 'position': (0.0, half[1], 0.0), 'scale': half}

    def one(primitives):
        kind, old = primitives[0]
        new = [(name, (value[0], type(value[1])(fields[name])) if name in fields else value) for name, value in old]
        return [(kind, [(name, (value[0], 'leaf') if name == 'node_name' else value) for name, value in new])]

    return boxes(data, one)


def leaf_settings(data):
    """The church's settings with the door's two surfaces alone."""
    tree = config.parse(bytearray(data))
    mine = (SURFACE, FAR_SURFACE)

    def materials(table):
        return table[0], [(name, value) for name, value in table[1] if name in mine]

    def levels(table):
        def listed(level):
            if level[0] != config.T_NAMED:
                return level
            return changed(level, 'surfaces', lambda names: (names[0], [n for n in names[1] if n[1] in mine]))

        return table[0], [(name, listed(level)) for name, level in table[1]]

    return config.serialize(changed(changed(tree, 'material_settings', materials), 'lod_hierrarchy', levels))


def build(live):
    """{the game's path: the bytes} of the pack; `live` gives the bytes of a path."""
    old, new = model_folder(church.CHURCH), model_folder(church.OPEN_CHURCH)
    files = {new + path.removeprefix(old): live(path) for path in source_paths()}
    meshes = {name: read_mesh(files[f'{new}render/{name}/converted_model']) for name in OLD_LEAF_TRIANGLES}
    leaf = {name: parted(*mesh, old_leaf(*mesh, name)) for name, mesh in meshes.items()}
    for name, (vertices, triangles) in meshes.items():
        kept = parted(vertices, triangles, ~old_leaf(vertices, triangles, name))
        files[f'{new}render/{name}/converted_model'] = write_mesh(*kept)
        path = f'{new}render/{name}/export_properties'
        files[path] = counted(files[path], *kept)
    for folder, box in OLD_LEAF_BOXES.items():
        path = f'{new}{folder}/exported_primitives'
        files[path] = without_the_box(files[path], box)
    fine = new + 'hq_collision/'
    files[fine + 'indices'] = fine_without_the_leaf(files[fine + 'vertices'], files[fine + 'indices'])

    flat = Flat(*leaf[SURFACE])
    for jamb in church.JAMBS:
        model = model_folder(church.model(jamb))
        files[model + 'settings'] = leaf_settings(live(old + 'settings'))
        drawn = []
        for name, (vertices, triangles) in leaf.items():
            cut = leaf_vertices(jamb, flat, vertices)
            places = positions(cut)
            drawn.append(places)
            surface = f'render/{name}/'
            files[model + surface + 'converted_model'] = write_mesh(cut, triangles)
            properties = counted(live(old + surface + 'export_properties'), cut, triangles)
            files[model + surface + 'export_properties'] = bounds(properties, places)
        files[model + 'render/export_properties'] = bounds(live(old + 'render/export_properties'), np.vstack(drawn))
        for folder in SOLID:
            path = f'{folder}/exported_primitives'
            files[model + path] = solid_box(live(old + path), jamb)
        handle.add(files, model, SURFACE, jamb.width / 2, -church.FOOT)
    return files


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('--paths', action='store_true', help='print the paths that --live has to hold')
    parser.add_argument('--live', type=Path)
    parser.add_argument('--out', type=Path)
    args = parser.parse_args()
    if args.paths:
        print('\n'.join(source_paths()))
        return
    if not args.live or not args.out or args.out.exists():
        parser.error('--live, and --out as a new folder')
    files = build(lambda path: (args.live / path).read_bytes())
    for path, data in files.items():
        (args.out / 'files' / path).parent.mkdir(parents=True, exist_ok=True)
        (args.out / 'files' / path).write_bytes(data)
    pack = {
        'format_version': 1, 'id': PACK_ID, 'version': VERSION, 'target_build': '0.26g',
        'description': "The church's double door: the church without the old leaf in its porch, and two leaves of it with handles",
        'operations': [{'op': 'add_file', 'path': path} for path in sorted(files)],
        'notes': ["made by srp-026g/scripts/church-door/make_pack.py from the game's church, which stays as it is"],
    }
    text = (json.dumps(pack, indent=2) + '\n').encode()
    (args.out / 'pack.json').write_bytes(text)
    text = pack_manifest.seal(args.out)
    print(f'{args.out}: {len(files)} files, {sum(map(len, files.values()))} bytes; '
          f'pack.json sha256 {hashlib.sha256(text).hexdigest()}')


if __name__ == '__main__':
    main()
