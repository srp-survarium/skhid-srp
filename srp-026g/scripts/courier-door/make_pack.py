#!/usr/bin/env python3
"""make_pack.py: the content pack of the courier's door, London's pale door made dirty (docs/notes/mission_maps.md).

usage: python3 -I make_pack.py --live <folder> --out <packs folder>/courier-door-<version>

--live  the pale door's files at their game paths, as the packs above this one leave them (`srp-game-data get` with
        --paths, for the paths that `--paths` of this script prints)
--out   the pack's folder (a new one): pack.json and files/, for the manifest's `pack` row (release/content.tsv)

The pack has a frame and a leaf of its own, with one material and one texture of their own, so London's door stays as
it is. The frame is London's whole. London's leaf is drawn only; this one also stops bodies, bullets and looks, and has
an iron handle on each face (../door-handle/handle.py).
Needs numpy and Pillow.
"""
import argparse
import hashlib
import importlib.util
import json
import struct
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
sys.path.insert(0, str(HERE.parent / 'mission-maps'))
sys.path.insert(0, str(HERE.parent / 'door-handle'))
import depot  # noqa: E402
import dirty_paint  # noqa: E402
import handle  # noqa: E402

sys.path.append(str(Path(__file__).resolve().parents[3] / 'release'))
import pack_manifest  # noqa: E402

_spec = importlib.util.spec_from_file_location('lobby_bulb_pack', HERE.parent / 'lobby-bulb/make_pack.py')
config = importlib.util.module_from_spec(_spec)   # for its reader and writer of the game's binary configs
_spec.loader.exec_module(config)

PACK_ID, VERSION = 'courier-door', '3'
PALE_TEXTURE, PALE_MATERIAL = 'level/level_09/the_door', 'ported/v032a/level/level_09/the_door'
DOOR = 'props/courier_door/courier_door'   # the new texture and the new material
MODELS = {'frame': 'ported/v032a/props/door/rama', 'leaf': 'ported/v032a/props/door/door'}
NEW_MODELS = 'props/courier_door/'
SURFACE = 'render/the_door/'
MAPS = ('', '_nmap', '_smap', '_fmap')
SOLID = ('collision/exported_primitives', 'walker_collision/exported_primitives')
# The leaf, from its hinge's middle: half its thickness, height and width.
LEAF_HALF = (0.036, 1.1, 0.55)
# How the texture's places grow: the corner that the door uses is the whole of the new picture.
STRETCH = (3.2, 2.0)
VERTEX, PLACE = 28, 24   # a vertex' bytes, and where in it the texture's place lies


def model_folder(model):
    return f'models/{model}.model/'


def texture(name, ending, kind):
    return f'textures/{name}{ending}.{kind}'


def source_paths():
    paths = [f'material_instances/{PALE_MATERIAL}.material']
    paths += [texture(PALE_TEXTURE, ending, kind) for ending in MAPS for kind in ('dds', 'options')]
    for part, model in MODELS.items():
        parts = ['settings', 'render/export_properties', SURFACE + 'export_properties', SURFACE + 'converted_model']
        paths += [model_folder(model) + path for path in parts + (list(SOLID) if part == 'frame' else [])]
    return paths


def changed(tree, change):
    """The tree with `change` asked for each of its strings."""
    kind, value = tree
    if kind == config.T_STR:
        return kind, change(value)
    if kind == config.T_NAMED:
        return kind, [(name, changed(child, change)) for name, child in value]
    if kind == config.T_INDEXED:
        return kind, [changed(child, change) for child in value]
    return tree


def renamed(data, names):
    """A binary config in which every string that is a name of `names` is the new one."""
    return config.serialize(changed(config.parse(bytearray(data)), lambda text: names.get(text, text)))


def stretched(mesh):
    """The mesh with its texture places grown from the corner of the old picture to the whole of the new."""
    out = bytearray(mesh)
    _, size, count = struct.unpack_from('<III', out)
    if (size - 4) // count != VERTEX:
        raise ValueError(f'a vertex has {(size - 4) // count} bytes, not {VERTEX}')
    for at in range(12 + PLACE, 12 + count * VERTEX, VERTEX):
        place = struct.unpack_from('<2e', out, at)
        struct.pack_into('<2e', out, at, *(old * by for old, by in zip(place, STRETCH)))
    return bytes(out)


def set_back(mesh):
    """The mesh moved back along the leaf's width, the model's z, by depot.LEAF_SET_BACK."""
    out = bytearray(mesh)
    _, _, count = struct.unpack_from('<III', out)
    for at in range(12, 12 + count * VERTEX, VERTEX):
        x, y, z = struct.unpack_from('<3f', out, at)
        struct.pack_into('<3f', out, at, x, y, z - depot.LEAF_SET_BACK)
    return bytes(out)


def solid_leaf(frames):
    """The leaf's solid shape, one box, in the frame's own form: `frames` has the same file of the frame."""
    tree = config.parse(bytearray(frames))
    boxes = dict(tree[1])['primitives'][1]
    leaf = {'rotation': (0.0, 0.0, 0.0), 'position': (0.0, LEAF_HALF[1], -depot.LEAF_SET_BACK), 'scale': LEAF_HALF}

    def of_the_leaf(name, node):
        if name in leaf:
            return node[0], type(node[1])(leaf[name])
        return (node[0], 'leaf') if name == 'node_name' else node

    kind, fields = boxes[0]
    boxes[:] = [(kind, [(name, of_the_leaf(name, node)) for name, node in fields])]
    return config.serialize(tree)


def build(live):
    """{the game's path: the bytes} of the pack; `live` gives the bytes of a path."""
    maps = dirty_paint.textures({ending: live(texture(PALE_TEXTURE, ending, 'dds')) for ending in MAPS})
    files = {texture(DOOR, ending, 'dds'): data for ending, data in maps.items()}
    files |= {texture(DOOR, ending, 'options'): live(texture(PALE_TEXTURE, ending, 'options')) for ending in MAPS}
    names = {PALE_TEXTURE + ending: DOOR + ending for ending in MAPS} | {PALE_MATERIAL: DOOR}
    files[f'material_instances/{DOOR}.material'] = renamed(live(f'material_instances/{PALE_MATERIAL}.material'), names)
    for part, model in MODELS.items():
        old, new = model_folder(model), model_folder(NEW_MODELS + part)
        for path in ('settings', SURFACE + 'export_properties'):
            files[new + path] = renamed(live(old + path), names)
        files[new + 'render/export_properties'] = live(old + 'render/export_properties')
        files[new + SURFACE + 'converted_model'] = stretched(live(old + SURFACE + 'converted_model'))
        for path in SOLID:
            frames = live(model_folder(MODELS['frame']) + path)
            files[new + path] = frames if part == 'frame' else solid_leaf(frames)
    leaf = model_folder(NEW_MODELS + 'leaf')
    mesh = set_back(files[leaf + SURFACE + 'converted_model'])
    files[leaf + SURFACE + 'converted_model'] = mesh
    for path in (SURFACE + 'export_properties', 'render/export_properties'):
        files[leaf + path] = handle.widened(files[leaf + path], handle.mesh_of(mesh)[0], keep=False)
    # the leaf stands a sill above the floor, stretched upwards to its frame (mission-maps/depot.py)
    handle.add(files, model_folder(NEW_MODELS + 'leaf'), SURFACE.split('/')[1], depot.LEAF_ARM,
               -depot.SILL / depot.DOOR_HIGH, depot.DOOR_HIGH)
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
        'description': "The door of the courier's room: London's pale door made dirty, its frame and its solid leaf with a handle",
        'operations': [{'op': 'add_file', 'path': path} for path in sorted(files)],
        'notes': ["made by srp-026g/scripts/courier-door/make_pack.py from London's door, which stays as it is"],
    }
    text = (json.dumps(pack, indent=2) + '\n').encode()
    (args.out / 'pack.json').write_bytes(text)
    text = pack_manifest.seal(args.out)
    print(f'{args.out}: {len(files)} files, {sum(map(len, files.values()))} bytes; '
          f'pack.json sha256 {hashlib.sha256(text).hexdigest()}')


if __name__ == '__main__':
    main()
