#!/usr/bin/env python3
"""Build the five Duty "Bastion" items for the 0.26g content composer.

Pass the two saved inputs with --source (the two-outfit fitting's source
directory) and --fit (the approved Duty jacket export). The latter replaces
the three jackets with both sets of export properties and supplies the
triangle order for the world and first-person glove guards.
The boot shaft uses the named leather panels in the original fitting index.

The composer installs the icons and dictionary entries. Prices, armour values
and the five-piece bonus live in content-edit, with names in localization.
"""
import argparse
import hashlib
import json
from pathlib import Path
import struct
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / 'research-mode'))
import bcw  # noqa: E402

PACK = 'duty-bastion'
VERSION = '1'
ITEMS = ('d02_helmet', 'd02_torso', 'd02_legs', 'd02_gloves', 'd02_boots')
CUTS = ('armor', 'armor_short', 'armor_long')
DICTIONARY = 'gameplay/db_static_dictionaries'


def jackets(fit):
    """Reject a partial refit, including a new mesh with the old bounds."""
    paths = {}
    manifest = json.loads((fit / 'manifest.json').read_text())['slots']
    for cut in CUTS:
        model = f'd02f_{cut}'
        directory = f'models/ported/duty02fit/{model}.skinned_model/render'
        surface = f'{directory}/{model}_s'
        mesh = f'{surface}/converted_model'
        for path in (mesh, f'{surface}/export_properties', f'{directory}/export_properties'):
            paths[path] = fit / 'files' / path
        raw = paths[mesh].read_bytes()
        if hashlib.sha256(raw).hexdigest() != manifest[cut]['sha256']:
            raise ValueError(f'{model} differs from the approved fitting')
        props = bcw.load(paths[f'{surface}/export_properties'])
        if props['bounding_box'] != bcw.load(paths[f'{directory}/export_properties'])['bounding_box']:
            raise ValueError(f'{model} has inconsistent bounds')
        stats = props['source']
        if [stats['vertices'], stats['primitives']] != manifest[cut]['after']:
            raise ValueError(f'{model} has stale vertex or triangle counts')
    return paths


def check_surface(path, raw):
    """Check the native four-weight vertex stream and triangle list per draw."""
    props = bcw.load(path.with_name('export_properties'))['source']
    vertices, indices = props['vertices'], props['indices']
    if not (0 < vertices <= 65535 and indices == 3 * props['primitives'] > 0):
        raise ValueError(f'{path} has invalid mesh counts')
    offset = 12 + vertices * 48
    if (len(raw) != offset + 12 + indices * 2
            or struct.unpack_from('<III', raw) != (3, 4 + vertices * 48, vertices)
            or struct.unpack_from('<III', raw, offset) != (4, 4 + indices * 2, indices)):
        raise ValueError(f'{path} has inconsistent buffer sizes')
    if max(i for i, in struct.iter_unpack('<H', memoryview(raw)[offset + 12:])) >= vertices:
        raise ValueError(f'{path} has an out-of-range index')


def boot_tops(art, source):
    """Continue both leather shafts inside the trouser cuffs, leaving the guards and folded rims in place."""
    model = 'd02f_boots'
    surface = model + '_s'
    directory = f'models/ported/duty02fit/{model}.skinned_model/render'
    mesh = f'{directory}/{surface}/converted_model'
    raw = bytearray((art / 'files' / mesh).read_bytes())
    pieces = json.loads((source / 'index' / 'boots.json').read_text())['parts'][surface]
    # The upper row of F02 is the open end of the leather, already rigid to
    # the shin. Follow the shin 29 mm under the hem and take the edge in 4%.
    for key, side in [('F02R', 1), ('F02L', -1)]:
        start, length, _, _ = pieces[key]
        changed = 0
        for index in range(start, start + length):
            at = 12 + 48 * index
            x, y, z = struct.unpack_from('<3f', raw, at)
            if y > .311:
                cx = side * .146
                struct.pack_into('<3f', raw, at, cx + .96 * (x - cx) - side * .0025,
                                 y + .029, -.0535 + .96 * (z + .0535) + .0055)
                changed += 1
        if changed != 23:
            raise ValueError(f'Unexpected upper edge of {key}')
    count, = struct.unpack_from('<I', raw, 8)
    points = list(struct.iter_unpack('<3f36x', raw[12:12 + 48 * count]))
    bounds = {key: tuple(op(values) for values in zip(*points)) for key, op in [('min', min), ('max', max)]}
    result = {mesh: bytes(raw)}
    for path in (f'{directory}/{surface}/export_properties', f'{directory}/export_properties'):
        props = bcw.load(art / 'files' / path)
        props['bounding_box'] = bounds
        result[path] = bcw.dump(props)
    return result


def guard_order(source, fit, key):
    """Reuse transformed guard vertices. Keep each complete triangle in winding order."""
    raw = source.read_bytes()
    order = json.loads((fit / 'guard-order.json').read_text())[key]
    if hashlib.sha256(raw).hexdigest() != order['original']:
        raise ValueError(f'The {key} order belongs to a different guard')
    count, = struct.unpack_from('<I', raw, 8)
    offset = 12 + count * 48
    triangles = list(struct.iter_unpack('<HHH', memoryview(raw)[offset + 12:]))
    if sorted(order['triangles']) != list(range(len(triangles))):
        raise ValueError(f'Incomplete {key} triangle list')
    vertices = {}
    indices = bytearray()
    for i in order['triangles']:
        for j in triangles[i]:
            indices.extend(struct.pack('<H', vertices.setdefault(j, len(vertices))))
    if len(vertices) != count:
        raise ValueError(f'Unused {key} vertex')
    stream = b''.join(raw[12 + j * 48:12 + (j + 1) * 48] for j in vertices)
    result = raw[:12] + stream + raw[offset:offset + 12] + indices
    if hashlib.sha256(result).hexdigest() != order['result']:
        raise ValueError(f'{key} differs from the checked draw')
    return result


def write_pack(source, fit, out):
    art = source / 'duty-monolith-1'
    game = source / 'inputs'
    equipment = json.loads((source / 'equipment.json').read_text())
    ids = dict(equipment['items'])
    rows = {r['name']: r for r in bcw.load(game / DICTIONARY)['items_dict'] if r['name'] in ITEMS}
    operations = []
    files = {}
    replacements = jackets(fit)
    for op in json.loads((art / 'pack.json').read_text())['operations']:
        path = op['path']
        if not path.startswith(('models/ported/duty02fit/', 'textures/ported/duty02fit/',
                                'material_instances/ported/duty02fit/')):
            continue
        if op['op'] != 'add_file' or path in files:
            raise ValueError(f'Unexpected fitting operation on {path}')
        files[path] = replacements.pop(path, art / 'files' / path)
        operations.append(op)
    if replacements:
        raise ValueError(f'Jacket files missing from the source pack: {sorted(replacements)}')
    icons = []
    for name in ITEMS:
        ident = ids[name]
        config = rows[name]['cfg_name']
        row, col = equipment['icons'][name]
        if (rows[name]['dict_id'] != ident or bcw.load(game / config)['ui_desc']['icon'] != [row, col]):
            raise ValueError(f'{name} has a different item ID or icon')
        files[config] = game / config
        operations.append({'op': 'add_file', 'path': config})
        icons.append({'row': row, 'col': col, 'source': f'icons/{ident}.png'})
    operations.append({'op': 'dictionary_add', 'table': 'items_dict', 'entries': [rows[k] for k in ITEMS]})
    operations.append({'op': 'atlas_icons_add', 'icons': icons})
    if out.exists() and any(out.iterdir()):
        raise FileExistsError(f'Use an empty output folder: {out}')
    inputs = {f'files/{path}': src for path, src in files.items()}
    for icon in icons:
        inputs[icon['source']] = source / icon['source']
    boot = boot_tops(art, source)
    guards = {f'd02f_{key}_s': key for key in ('guard', 'guard_hud')}
    # Pin every input the composer will read, including the artist's geometry.
    digest = hashlib.sha256()
    for path, src in sorted(inputs.items()):
        relative = path.removeprefix('files/')
        data = boot.pop(relative) if relative in boot else src.read_bytes()
        if src.name == 'converted_model' and src.parent.name in guards:
            data = guard_order(src, fit, guards.pop(src.parent.name))
        if src.name == 'converted_model':
            check_surface(src, data)
        digest.update(path.encode() + b'\0' + hashlib.sha256(data).digest())
        (out / path).parent.mkdir(parents=True, exist_ok=True)
        (out / path).write_bytes(data)
    if boot:
        raise ValueError(f'Missing fitted boot files: {sorted(boot)}')
    if guards:
        raise ValueError(f'Missing glove guards: {sorted(guards)}')
    manifest = {'format_version': 1, 'id': PACK, 'version': VERSION, 'target_build': '0.26g',
                'operations': operations,
                'notes': ['Duty "Bastion", five separate 0.26g items after the old concept sheet.',
                          'Source files SHA-256 ' + digest.hexdigest()]}
    raw = (json.dumps(manifest, ensure_ascii=False, indent=2) + '\n').encode()
    (out / 'pack.json').write_bytes(raw)
    print(f'{PACK}@{VERSION}: {len(ITEMS)} items, {len(operations)} operations, '
          f'pack.json {hashlib.sha256(raw).hexdigest()}')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--source', type=Path, required=True)
    parser.add_argument('--fit', type=Path, required=True)
    parser.add_argument('--out', type=Path, required=True)
    args = parser.parse_args()
    write_pack(args.source, args.fit, args.out)
