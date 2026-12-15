#!/usr/bin/env python3
"""bipod.py: the RPD's bipod form laid over the packs (docs/notes/visor-switch.md, "The RPD's bipod").

usage: python3 -I bipod.py --donor <0.23h resources.db> --stock <0.26g resources.db> --game-data <srp-game-data>
                           --unwrap <weapon-decal-uv's unwrap> --packs <packs folder> --modules <n> <m> --decal-uv <n> <m>
       python3 -I bipod.py --edit <players' gameplay/db_static_dictionaries>
       (numpy)

0.23h is the first build with an RPD; its mesh has a bipod, unfolded, on the rig's two leg bones
(bn_nozhka01, bn_nozhka02) under the gas block. 0.26g deleted the bipod and kept the bones, moved to
the origin; 0.69d0's model, the gun players draw (remodel-069.md), is 0.26g's mesh. The bipod is the
parts of 0.23h's mesh that 0.26g's lacks: each connected part whose vertices lie a median of more
than GAP from 0.26g's mesh. The live clips still move the leg bones at 0.23h's hinge.

  weapon-modules@<m>   the RPD's two bodies again at weapons/remodel_069/rpd_bipod/rpd_bipod{,_bare},
                       each with the bipod as a surface of its own (bipod_s, the one-weight vertex of
                       the bodies, a vertex on its heaviest bone) drawn with 0.23h's material
                       (weapons/rpd: 0.26g's texture keeps the bipod's paint at 0.23h's coordinates, and
                       its camouflage mask paints it), the leg bones bound at 0.23h's hinge (no vertex
                       of the gun is on them), the box grown by it; a record of the modules table for
                       the form: the RPD's (its slots, pose, parts and fits) with the form's bare body.
  weapon-decal-uv@<m>  the decal coordinates of the two new bodies: the RPD's for its surface, unwrap's
                       for the bipod's.

--edit writes ../content-edit/rpd-bipod-item-1.json: the form's dictionary row and an
items_compatibility row of the form with every item the RPD has one with (its ammunition, scopes,
muzzle devices, grips, its own camouflage). Prints each pack.json's sha256 for release/content.tsv.
"""
import argparse
import csv
import hashlib
import json
from pathlib import Path
import struct
import subprocess
import sys
import tempfile

import numpy as np

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / 'weapon-own-camo'))
sys.path.insert(0, str(HERE.parent / 'content-edit'))
sys.path.insert(0, str(HERE.parent / 'research-mode'))
import bcw  # noqa: E402
import content_edit  # noqa: E402
import painted  # noqa: E402

GAP = 0.003                      # m: a part of 0.23h's mesh this far from 0.26g's is not 0.26g's
LIVE_MODEL = 'weapons/rpd/rpd'   # 0.23h's and 0.26g's model of the RPD
SURFACE = 'rpd_s'
BIPOD = 'bipod_s'
STRIDE = 36                      # the bodies' one-weight vertex
TABLE = 'gameplay/weapon_modules.srpm'
DICTIONARY = 'gameplay/db_static_dictionaries'
ITEMS = HERE.parent / 'content-edit' / 'items.tsv'
EDIT = HERE.parent / 'content-edit' / 'rpd-bipod-item-1.json'


def form():
    """(the form's dict id and name, its base's) from items.tsv: the row whose `form` is the RPD."""
    with ITEMS.open(encoding='utf-8') as source:
        rows = list(csv.DictReader((line for line in source if not line.startswith('#')), delimiter='\t'))
    ids = {row['name']: int(row['items']) for row in rows}
    (row,) = [row for row in rows if row['form'] == 'rpd']
    return int(row['items']), row['name'], ids['rpd'], 'rpd'


def mesh(data):
    """(vertex rows as bytes, stride, triangles) of a converted_model."""
    kind, size, count = struct.unpack_from('<III', data)
    stride = (size - 4) // count
    assert kind == 3 and size == 4 + count * stride, (kind, size, count)
    rows = np.frombuffer(data, np.uint8, count * stride, 12).reshape(count, stride)
    kind, index_size, indices = struct.unpack_from('<III', data, 8 + size)
    assert kind == 4 and index_size == 4 + 2 * indices and len(data) == 8 + size + 8 + index_size
    triangles = np.frombuffer(data, '<u2', indices, 20 + size).reshape(-1, 3).astype(np.int64)
    return rows, stride, triangles


def positions(rows):
    return rows[:, :12].copy().view('<f4').reshape(-1, 3).astype(np.float64)


def converted(rows, triangles):
    """A converted_model of `rows` (STRIDE bytes each) and `triangles`."""
    indices = triangles.astype('<u2').tobytes()
    return (struct.pack('<III', 3, 4 + len(rows) * STRIDE, len(rows)) + rows.tobytes()
            + struct.pack('<III', 4, 4 + len(indices), len(indices) // 2) + indices)


def parts(rows, triangles):
    """Each vertex's part: joined by a triangle or by sharing a position (a seam's split vertices)."""
    parent = np.arange(len(rows))

    def root(a):
        while parent[a] != a:
            parent[a] = parent[parent[a]]
            a = parent[a]
        return a

    def join(a, b):
        a, b = root(a), root(b)
        if a != b:
            parent[a] = b

    for a, b, c in triangles:
        join(a, b)
        join(b, c)
    first = {}
    for i, p in enumerate(np.round(positions(rows), 5)):
        join(i, first.setdefault(tuple(p), i))
    return np.array([root(i) for i in range(len(rows))])


def nearest(points, cloud):
    out = np.empty(len(points))
    for at in range(0, len(points), 256):
        d = ((points[at:at + 256, None, :] - cloud[None, :, :]) ** 2).sum(-1)
        out[at:at + 256] = np.sqrt(d.min(1))
    return out


def bipod(donor, stock):
    """The bipod of 0.23h's converted_model `donor` that 0.26g's `stock` lacks: (its rows in the
    bodies' one-weight vertex, its triangles, the bones it is on)."""
    rows, stride, triangles = mesh(donor)
    assert stride == 40, stride  # position, two bones and a weight, normal, tangent, binormal, uv
    part = parts(rows, triangles)
    gap = nearest(positions(rows), positions(mesh(stock)[0]))
    away = {p for p in set(part) if np.median(gap[part == p]) > GAP}
    keep = np.isin(part, list(away))
    kept_triangles = triangles[keep[triangles].all(1)]
    assert keep[triangles].all(1).sum() == keep[triangles].any(1).sum(), 'a triangle spans the bipod and the gun'
    index = np.cumsum(keep) - 1
    donor_rows = rows[keep]
    weight = donor_rows[:, 16:20].copy().view('<f4')[:, 0]
    out = np.zeros((len(donor_rows), STRIDE), np.uint8)
    out[:, :12] = donor_rows[:, :12]
    out[:, 12] = np.where(weight >= 0.5, donor_rows[:, 12], donor_rows[:, 13])
    out[:, 16:20] = donor_rows[:, 20:24]
    out[:, 20:23], out[:, 23] = donor_rows[:, 24:27], 0xFF
    out[:, 24:27], out[:, 27] = donor_rows[:, 28:31], 0xFF
    out[:, 28:36] = donor_rows[:, 32:40]
    print(f'bipod: {len(away)} parts of 0.23h\'s mesh, {len(out)} vertices, {len(kept_triangles)} triangles, '
          f'on bones {sorted(set(out[:, 12].tolist()))}', flush=True)
    return out, index[kept_triangles], set(out[:, 12].tolist())


def bind_entries(data):
    """{bone: (its name and value bytes)} of a bind_pose, in order: u16 count, then each bone's name,
    a NUL and nine floats (position, rotation, scale)."""
    count, = struct.unpack_from('<H', data)
    out, at = {}, 2
    for _ in range(count):
        end = data.index(0, at)
        out[data[at:end].decode()] = data[at:end + 37]
        at = end + 37
    assert at == len(data)
    return out


def rebound(body, donor, bones, names):
    """`body`'s bind_pose with `bones` (indices) bound as in `donor`'s."""
    ours, theirs = bind_entries(body), bind_entries(donor)
    assert list(ours) == list(theirs) == names, 'the rigs differ'
    for bone in bones:
        ours[names[bone]] = theirs[names[bone]]
    return struct.pack('<H', len(ours)) + b''.join(ours.values())


def box(points):
    """A render box (`bounding_box`): the mesh's, turned half about y as the engine turns it back."""
    turned = points * (-1.0, 1.0, -1.0)
    return {'min': tuple(float(v) for v in turned.min(0)), 'max': tuple(float(v) for v in turned.max(0))}


def joined(a, b):
    return {'min': tuple(map(min, a['min'], b['min'])), 'max': tuple(map(max, a['max'], b['max']))}


def get(game_data, db, paths):
    with tempfile.TemporaryDirectory() as out:
        subprocess.run([game_data, 'get', '--db', db, '--out', Path(out) / 'f', *paths], check=True,
                       stdout=subprocess.DEVNULL)
        return {p: (Path(out) / 'f' / p).read_bytes() for p in paths}


def lay(args):
    dict_id, name, base, base_name = form()
    model = f'models/{LIVE_MODEL}.skinned_model/'
    wanted = [model + f'render/{SURFACE}/converted_model', model + 'render/bind_pose', model + 'settings',
              model + f'render/{SURFACE}/export_properties']
    donor = get(args.game_data, args.donor, wanted)
    stock = get(args.game_data, args.stock, wanted[:1])
    rows, triangles, bones = bipod(donor[wanted[0]], stock[wanted[0]])
    surface = converted(rows, triangles)
    material = bcw.loads(donor[model + 'settings'])['material_settings'][SURFACE]['material_name']
    texture = bcw.loads(donor[wanted[3]])['source']['texture_name']

    src = args.packs / f'weapon-modules-{args.modules[0]}'
    record = json.loads(src.with_suffix('.modules-069d.json').read_text())
    gun = dict(record['guns'][base_name])
    folder = f"models/{gun['model'].rsplit('/', 1)[0]}/"
    files = src / 'files'
    ours = bind_entries((files / f"models/{gun['model']}.skinned_model/render/bind_pose").read_bytes())
    theirs = bind_entries(donor[model + 'render/bind_pose'])
    names = list(ours)
    used = set()
    for key in ('model', 'bare'):
        own, _, _ = mesh((files / f"models/{gun[key]}.skinned_model/render/{SURFACE}/converted_model").read_bytes())
        used |= set(own[:, 12].tolist())
    rebind = bones - used
    assert rebind and all(ours[names[b]] == theirs[names[b]] for b in bones & used), \
        'a bone of the bipod that the gun is on too is bound elsewhere than in 0.23h'
    print('bound at 0.23h\'s place: ' + ', '.join(names[b] for b in sorted(rebind)), flush=True)
    bipod_box = box(positions(rows))
    new_folder = f"{folder.rstrip('/').rsplit('/', 1)[0]}/{name}/"
    added = {}
    for path in sorted((files / folder).rglob('*')):
        if not path.is_file():
            continue
        rel = path.relative_to(files).as_posix()
        assert rel.startswith(folder + base_name), rel
        moved = new_folder + name + rel[len(folder + base_name):]
        data = path.read_bytes()
        if path.name == 'settings':
            settings = bcw.loads(data)
            settings['lod_hierrarchy']['LOD0']['surfaces'].append(BIPOD)
            settings['material_settings'][BIPOD] = {'material_name': material, 'used_in_portals': False}
            data = bcw.dump(settings)
            body = moved.rsplit('/', 1)[0] + '/render/'
            properties = bcw.loads((path.parent / f'render/{SURFACE}/export_properties').read_bytes())
            properties['source'] = {'indices': int(triangles.size), 'primitives': len(triangles),
                                    'mesh_name': f'|rpd|0.23h|{BIPOD}', 'texture_name': texture, 'vertices': len(rows)}
            properties['bounding_box'] = bipod_box
            added[body + f'{BIPOD}/converted_model'] = surface
            added[body + f'{BIPOD}/export_properties'] = bcw.dump(properties)
        elif path.name == 'bind_pose':
            data = rebound(data, donor[model + 'render/bind_pose'], rebind, names)
        elif path.name == 'export_properties' and path.parent.name == 'render':
            properties = bcw.loads(data)
            properties['bounding_box'] = joined(properties['bounding_box'], bipod_box)
            data = bcw.dump(properties)
        added[moved] = data
    for key in ('model', 'bare'):
        gun[key] = new_folder[7:] + name + gun[key][len(folder[7:] + base_name):]
    record['guns'][name] = gun
    record.setdefault('forms', {})[name] = [dict_id, base_name]
    table = painted.alias((files / TABLE).read_bytes(), base, dict_id, gun['bare'])
    record['table_bytes'] = len(table)
    record['files'] += len(added)
    note = (f"the RPD's bipod form ({name}, {dict_id}; scripts/weapon-modules/bipod.py): the RPD's two bodies "
            f"at weapons/remodel_069/{name}/{name}{{,_bare}} with 0.23h's bipod ({len(triangles)} triangles, "
            f"surface {BIPOD}, material {material}, the leg bones bound at 0.23h's hinge) and the form's record "
            f"of the modules table (the RPD's, with that bare body); every other file @{args.modules[0]}'s")
    return dict_id, name, record, table, added, note, folder + base_name, new_folder + name


def unwrapped(unwrap, data, work):
    source, target = work / 'bipod', work / 'bipod.uv'
    source.write_bytes(data)
    subprocess.run([unwrap, source, target], check=True)
    return target.read_bytes()


def build(args):
    dict_id, name, record, table, added, note, old, new = lay(args)
    src = args.packs / f'weapon-modules-{args.modules[0]}'
    decals = args.packs / f'weapon-decal-uv-{args.decal_uv[0]}'
    destinations = [f'weapon-modules-{args.modules[1]}', f'weapon-modules-{args.modules[1]}.modules-069d.json',
                    f'weapon-decal-uv-{args.decal_uv[1]}']
    for dest in destinations:
        if (args.packs / dest).exists():
            raise FileExistsError(args.packs / dest)
    with tempfile.TemporaryDirectory(dir=args.packs) as stage:
        work = Path(stage)
        mods, uv = work / destinations[0], work / destinations[2]
        pack = painted.advance(src, mods, added, {TABLE: table}, note)
        (mods / 'pack.json').write_text(json.dumps(pack, indent=2) + '\n')
        (work / destinations[1]).write_text(json.dumps(record, indent=2) + '\n')
        ops = {op['path']: op for op in json.loads((decals / 'pack.json').read_text())['operations']}
        charts, charted = {}, {}
        for path, op in ops.items():
            if path.startswith(old + '.') or path.startswith(old + '_bare.'):
                moved = new + path[len(old):]
                charts[moved] = dict(op, path=moved)
                charted[moved] = (decals / 'files' / path).read_bytes()
        assert charts, f'no decal coordinates of {old}'
        for path, data in added.items():
            if path.endswith(f'/{BIPOD}/converted_model'):
                mesh_uv = unwrapped(args.unwrap, data, work)
                charted[path] = mesh_uv
                charts[path] = {'op': 'replace_file', 'path': path, 'base_sha256': hashlib.sha256(data).hexdigest()}
                before, after = (struct.unpack_from('<I', m, 8)[0] for m in (data, mesh_uv))
                props = path.rsplit('/', 1)[0] + '/export_properties'
                if before != after:
                    updated = bytearray(added[props])
                    content_edit.set_number(updated, 'source/vertices', before, after)
                    charted[props] = bytes(updated)
                    charts[props] = {'op': 'replace_file', 'path': props,
                                     'base_sha256': hashlib.sha256(added[props]).hexdigest()}
        uv_pack = painted.advance(decals, uv, charted, {}, f"the decal coordinates of the RPD's bipod form "
                                  f"(weapon-modules@{args.modules[1]})")
        for op in uv_pack['operations']:
            if op['path'] in charts:
                op.update(charts[op['path']])
                assert hashlib.sha256((mods / 'files' / op['path']).read_bytes()).hexdigest() == op['base_sha256'], op['path']
        (uv / 'pack.json').write_text(json.dumps(uv_pack, indent=2) + '\n')
        for dest in (mods, uv):
            print(f"{dest.name}\t{hashlib.sha256((dest / 'pack.json').read_bytes()).hexdigest()}")
        for dest in destinations:
            (work / dest).rename(args.packs / dest)


def edit(dictionary):
    """rpd-bipod-item-1.json of the players' dictionary."""
    dict_id, name, base, _ = form()
    d = bcw.load(dictionary)
    entries = sorted(e['dict_id'] for e in d['items_dict'])
    before = max(i for i in entries if i < dict_id)
    rows = []
    for key, row in sorted(d['items_compatibility'].items()):
        if base not in (row['first_item'], row['second_item']):
            continue
        other = row['second_item'] if row['first_item'] == base else row['first_item']
        value = {'first_item': dict_id if row['first_item'] == base else other,
                 'second_item': dict_id if row['second_item'] == base else other}
        rows.append({'files': [DICTIONARY], 'table': 'items_compatibility',
                     'key': f'compatibility_{other}{dict_id:05d}', 'value': value})
    assert len({r['key'] for r in rows}) == len(rows) and not {r['key'] for r in rows} & set(d['items_compatibility'])
    out = {
        '_about': (f"The RPD's bipod form, {name} ({dict_id}; docs/notes/visor-switch.md, \"The RPD's bipod\"): its "
                   f"dictionary row, made like the RPD's, its config the RPD's made at the manifest's end "
                   f"(rpd-bipod-config-1.json); an items_compatibility row of it with each of the {len(rows)} items "
                   f"the RPD has one with (its ammunition, scopes, muzzle devices, grips, its own camouflage), so "
                   f"what the RPD wears and loads the form does (made by scripts/weapon-modules/bipod.py --edit)."),
        'add_entry': [{'files': DICTIONARY, 'list': 'items_dict', 'after': {'dict_id': before}, 'like': {'dict_id': base},
                       'values': {'dict_id': dict_id, 'name': name,
                                  'cfg_name': f'gameplay/items/weapons/forms/wpn_{name}.options'}}],
        'add_value': rows,
    }
    EDIT.write_text(json.dumps(out, indent=1, ensure_ascii=False) + '\n')
    print(f'{EDIT.name}: {len(rows)} compatibility rows')


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument('--edit', type=Path)
    ap.add_argument('--donor')
    ap.add_argument('--stock')
    ap.add_argument('--game-data')
    ap.add_argument('--unwrap', type=Path)
    ap.add_argument('--packs', type=Path)
    ap.add_argument('--modules', nargs=2)
    ap.add_argument('--decal-uv', nargs=2)
    args = ap.parse_args()
    if args.edit:
        edit(args.edit)
    else:
        build(args)


if __name__ == '__main__':
    main()
