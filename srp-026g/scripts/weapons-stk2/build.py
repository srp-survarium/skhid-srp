#!/usr/bin/env python3
"""Build the two forms from PR #2353's corrected weapons-stk2@2 donor.
See docs/notes/weapons-stk2.md for inputs and rebuild commands.
"""
import argparse
import copy
from hashlib import sha256
import json
from pathlib import Path
import shutil
import struct
import sys
import tempfile

import numpy as np

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent / 'weapon-modules')]
import bipod as mesh
from bipod import bcw, content_edit, painted
from modules import Table

DONOR = '0ff3a24ba957d680c5fd26251d0f8664299cb2c06666473aa8522f6c5766c568'
GUNS = json.loads((HERE / 'guns.json').read_text())['guns']


def subset(rows, triangles, keep):
    used, remapped = np.unique(triangles[keep].ravel(), return_inverse=True)
    return rows[used], remapped.reshape(-1, 3)


def split(surface, data, spec):
    """Split at existing triangle edges. The light on the short body stays on it."""
    rows, stride, tris = mesh.mesh(data)
    assert stride == 36
    points = mesh.positions(rows)
    islands = mesh.parts(rows, tris)
    low, high = points[tris].min(1), points[tris].max(1)
    tip = np.zeros(len(tris), dtype=bool)
    rail = np.zeros_like(tip)
    sights = np.zeros_like(tip)
    if surface == 'ak74_03_s':
        # The first ring of the factory end piece, shared by both meshes.
        edge = spec['seats']['tip'][2]
        tip = low[:, 2] >= edge - 1e-5
        assert tip.any() and np.max(high[~tip, 2]) <= edge + 1e-5
    if surface == 'ak74_04_s':
        rail = high[:, 2] < .2
        assert rail.any() and np.all(low[~rail, 2] > .2)
    for rule in spec['sights']:
        if rule['surface'] != surface:
            continue
        lo, hi = rule['box']
        selected = np.zeros(len(rows), dtype=bool)
        for label in np.unique(islands):
            at = islands == label
            if (points[at].min(0) >= lo).all() and (points[at].max(0) <= hi).all():
                selected |= at
        assert selected.any(), (surface, rule)
        sights |= selected[tris].all(1)
    assert not (tip & (sights | rail)).any()
    return {key: subset(rows, tris, keep) for key, keep in
            [('bare', ~(tip | sights | rail)), ('sights', sights | rail), ('rail', rail), ('tip', tip)]
            if keep.any()}


def bounds(points):
    lo, hi = points.min(0), points.max(0)
    center = (hi + lo)/2
    return ({'min': tuple(map(float, lo)), 'max': tuple(map(float, hi))},
            {'center': tuple(map(float, center)), 'radius': float(np.linalg.norm(hi - center))})


def static_part(out, model, template, surfaces, materials, origin):
    """Rigid .model on the offset bone. Keep tangent axes and convert float UV to half2."""
    path = f'models/{model}.model/'
    settings = bcw.load(template / 'settings')
    settings['lod_hierrarchy']['LOD0']['surfaces'] = sorted(surfaces)
    settings['material_settings'] = {name: materials[name] for name in surfaces}
    out[path + 'settings'] = bcw.dump(settings)
    clouds = []
    for name, (rows, tris) in surfaces.items():
        assert (rows[:, 12] == 1).all(), 'a moving part must stay skinned'
        local = (mesh.positions(rows) - origin).astype('<f4')
        clouds.append(local)
        uv = rows[:, 28:].copy().view('<f4').astype('<f2')
        basis = rows[:, 16:28].copy()
        basis[:, [7, 11]] = 255
        data = np.column_stack((local.view(np.uint8), basis, uv.view(np.uint8))).tobytes()
        assert len(data) == 28*len(rows)
        indices = tris.astype('<u2').tobytes()
        dest = path + f'render/{name}/'
        out[dest + 'converted_model'] = (struct.pack('<III', 3, 4+len(data), len(rows)) + data
                                         + struct.pack('<III', 4, 4+len(indices), tris.size) + indices)
        box, sphere = bounds(local)
        source = {'indices': tris.size, 'primitives': len(tris), 'mesh_name': '|' + name,
                  'texture_name': '', 'vertices': len(rows)}
        out[dest + 'export_properties'] = bcw.dump({'bounding_box': box, 'bounding_sphere': sphere,
                                                   'source': source, 'type': 0, 'version': 0})
    box, _ = bounds(np.concatenate(clouds))
    out[path + 'render/export_properties'] = bcw.dump({'type': 1, 'version': 0, 'bounding_box': box,
                                                        'src_filename': model + '.model'})


def bodies(donor, files, name, spec, out, table, record):
    src = donor / ('models/' + spec['model'] + '.skinned_model')
    base = files / 'models/weapons/remodel_069/ak_74m/ak_74m.skinned_model'
    for leaf in ('skeleton', 'render/bind_pose'):
        assert (src / leaf).read_bytes() == (base / leaf).read_bytes(), leaf
    model = f'weapons/remodel_069/{name}/{name}'
    whole = f'models/{model}.skinned_model/'
    bare = f'models/{model}_bare.skinned_model/'
    settings = bcw.load(src / 'settings')
    props = bcw.load(src / 'render/export_properties')
    aim, = [loc for loc in props['locators'] if loc['name'] == 'aim']
    parts = {key: {} for key in ('bare', 'rail', 'sights', 'tip')}
    for path in sorted(src.rglob('*')):
        if path.is_file():
            leaf = path.relative_to(src).as_posix()
            data = path.read_bytes()
            if path.name == 'converted_model':
                # The old donor repeats the bone and stores fractional UVs
                # in bytes the one-weight shader leaves for the decal atlas.
                rows, stride, tris = mesh.mesh(data)
                assert stride == 36 and (rows[:, 12:16] == rows[:, 12:13]).all()
                rows = rows.copy()
                rows[:, 13:16] = 0
                rows[:, [23, 27]] = 255
                data = mesh.converted(rows, tris)
            out[whole + leaf] = data
            if leaf in ('skeleton', 'render/bind_pose', 'render/export_properties'):
                out[bare + leaf] = out[whole + leaf]
    for surface in settings['material_settings']:
        leaf = f'render/{surface}/converted_model'
        for key, piece in split(surface, out[whole + leaf], spec).items():
            parts[key][surface] = piece
    for surface, (rows, tris) in parts['bare'].items():
        leaf = f'render/{surface}/'
        out[bare + leaf + 'converted_model'] = mesh.converted(rows, tris)
        props = bcw.load(src / leaf / 'export_properties')
        props['source'].update(vertices=len(rows), primitives=len(tris), indices=tris.size)
        props['bounding_box'] = mesh.box(mesh.positions(rows))
        out[bare + leaf + 'export_properties'] = bcw.dump(props)
    materials = settings['material_settings']
    settings['lod_hierrarchy']['LOD0']['surfaces'] = sorted(parts['bare'])
    settings['material_settings'] = {s: materials[s] for s in parts['bare']}
    out[bare + 'settings'] = bcw.dump(settings)

    seats = spec['seats']
    template = files / 'models/weapons/modules_069/muzzlebrakes/ak74_m24x15_muzzlebrake.model'
    models = {}
    for key in ('rail', 'sights', 'tip'):
        models[key] = f'weapons/modules_069/stk2/{name}_{key}'
        origin = seats['tip' if key == 'tip' else 'mount']
        static_part(out, models[key], template, parts[key], materials, origin)
    table.add_gun(spec['id'], model, models, seats, aim)
    fits = copy.deepcopy(record['guns']['ak_74m']['plan']['fits'])
    carrier = {'module': name + '_rail', 'slot': 'scope_dovetail'}
    for fit in fits:
        fit['chain'] = [carrier] if fit['slot'] == 'picatinny_scope_medium' else []
    plan = {'fits': fits, 'carriers': {'picatinny_scope_medium': [carrier]},
            'parts': [{'module': name + '_' + k, 'slot': slot, 'stock': True}
                      for k, slot in [('sights', 'scope_dovetail'), ('tip', 'm24x15_muzzle')]]}
    record['guns'][name] = {'model': model, 'bare': model + '_bare', 'plan': plan, 'seats': seats}


def decals(added, unwrap, work):
    """Unwrap only new skinned surfaces. Rigid modules keep their native vertex layout."""
    charts, cache = {}, {}
    for path, data in added.items():
        if not path.endswith('/converted_model') or '.skinned_model/' not in path:
            continue
        if data not in cache:
            cache[data] = mesh.unwrapped(unwrap, data, work)
        charts[path] = cache[data]
        before, after = (struct.unpack_from('<I', b, 8)[0] for b in (data, charts[path]))
        if before != after:
            props = path.rsplit('/', 1)[0] + '/export_properties'
            updated = bytearray(added[props])
            content_edit.set_number(updated, 'source/vertices', before, after)
            charts[props] = bytes(updated)
    return charts


def assets(src, dest):
    """Keep the corrected textures, materials and atlas cells. Build all configs from current data."""
    pack = json.loads((src / 'pack.json').read_bytes())
    pack.update(version=dest.name.split('-')[-1], description='STK2 Tactical forms, materials and lobby icons')
    pack.pop('notes', None)
    ops = [op for op in pack['operations'] if op['op'] == 'atlas_icons_add' or
           op.get('path', '').startswith(('textures/', 'material_instances/'))]
    for op in ops:
        if op['op'] == 'add_file':
            path = Path('files') / op['path']
            (dest / path).parent.mkdir(exist_ok=True, parents=True)
            shutil.copyfile(src / path, dest / path)
    shutil.copytree(src / 'icons', dest / 'icons')
    pack['operations'] = ops
    return pack


def build(args):
    packs = args.packs
    donor = packs / 'weapons-stk2-2'
    assert sha256((donor / 'pack.json').read_bytes()).hexdigest() == DONOR
    src = packs / f'weapon-modules-{args.modules[0]}'
    decals_src = packs / f'weapon-decal-uv-{args.decal_uv[0]}'
    record = json.loads(src.with_suffix('.modules-069d.json').read_text())
    table = Table((src / 'files' / mesh.TABLE).read_bytes(), record['guns']['ak_74m']['plan']['fits'])
    added = {}
    for name, spec in GUNS.items():
        bodies(donor / 'files', src / 'files', name, spec, added, table, record)
    record['forms']['ak74_tactical_carbine'] = [GUNS['ak74_tactical_carbine']['id'], 'ak74_tactical']
    data = table.encode()
    record['table_bytes'] = len(data)
    with tempfile.TemporaryDirectory(dir=packs) as tmp:
        work = Path(tmp)
        art = work / f'weapons-stk2-{args.assets}'
        mods = work / f'weapon-modules-{args.modules[1]}'
        uv = work / f'weapon-decal-uv-{args.decal_uv[1]}'
        sidecar = mods.with_suffix('.modules-069d.json')
        for path in (art, mods, uv, sidecar):
            if (packs / path.name).exists():
                raise FileExistsError(packs / path.name)
        charts = decals(added, args.unwrap, work)
        note = 'STK2 Tactical and Carbine bodies, stock parts and fits (scripts/weapons-stk2/build.py)'
        manifests = {art: assets(donor, art),
                     mods: painted.advance(src, mods, added, {mesh.TABLE: data}, note),
                     uv: painted.advance(decals_src, uv, charts, {}, f'STK2 forms of {mods.name}')}
        for op in manifests[uv]['operations']:
            if op['path'] in charts:
                op.update(op='replace_file', base_sha256=sha256(added[op['path']]).hexdigest())
        sidecar.write_text(json.dumps(record, indent=2) + '\n')
        for dest, pack in manifests.items():
            path = dest / 'pack.json'
            path.write_text(json.dumps(pack, indent=2) + '\n')
            print(f"{pack['id']}@{pack['version']}\t{sha256(path.read_bytes()).hexdigest()}")
        for path in (*manifests, sidecar):
            path.rename(packs / path.name)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--packs', type=Path, required=True)
    parser.add_argument('--modules', nargs=2, required=True)
    parser.add_argument('--decal-uv', nargs=2, required=True)
    parser.add_argument('--assets', required=True)
    parser.add_argument('--unwrap', type=Path, required=True)
    build(parser.parse_args())
