"""rooms.py: what make_pack.py and make_edits.py share (exe patch 266, room acoustics).

The configs' codec, the 0.69d files' reader and the naming of what comes from 0.69d are the 0.69d sound
port's (sounds-069/port.py: every 0.69d sound under the segment `v069d`, each preset `v069d_<name>`).
"""
import math
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent / 'sounds-069'))
from port import (RES_COLLECTION, RES_COMPOSITE, RES_SINGLE, Files, config_path,  # noqa: E402,F401
                  moved, plain)


def composite_items(files, name):
    return plain(files.config(config_path(RES_COMPOSITE, name)))['composite_sound']['sound_items']


def collection_items(files, name):
    return plain(files.config(config_path(RES_COLLECTION, name)))['collection']['sound_items']


BED_PATH_MAX = 63          # the exe's bed path buffer (64 bytes with its NUL)
MAX_ENVIRONMENTS = 32      # the exe's tables per map
MAX_MESHES = 256
# The nine 0.69d maps whose zones 0.26g takes (projects/<level>/day_tdm: 0.69d's other modes and
# weathers load the same rooms), at the same coordinates as 0.26g's maps of the same level.
LEVELS = ('level_01', 'level_02', 'level_03', 'level_04', 'level_05', 'level_06', 'level_07', 'level_08',
          'level_09')
FOOT_MATERIALS = {'actor', 'actor_sprint', 'actor_crouch', 'actor_local', 'actor_local_sprint', 'actor_local_crouch'}
PAIRS = 'game_materials/material.pairs'


def materials(files):
    return {m['id']: m for m in plain(files.config('game_materials/game.materials'))['materials']
            if not m.get('deleted')}


def step_assignments(donor, live):
    """Match foot and surface by name. A donor non-slave surface uses its authored base material."""
    target = materials(live)
    source = materials(donor)
    by_name = {m['name']: m for m in source.values()}
    donor_pairs = {(p['mtrl_1_id'], p['mtrl_2_id']): p for p in plain(donor.config(PAIRS))['pairs']}
    for current in plain(live.config(PAIRS))['pairs']:
        foot = target[current['mtrl_1_id']]['name']
        if foot not in FOOT_MATERIALS:
            continue
        surface = target[current['mtrl_2_id']]['name']
        if surface not in by_name:
            continue  # No donor counterpart for this game's surface.
        ground = by_name[surface]
        if not ground['physic']['pair_slave']:
            ground = by_name[ground['physic']['base_material']]
        row = donor_pairs[by_name[foot]['id'], ground['id']]
        yield current, row


def rot(a):
    """resource-porter census level.py's rot(): world = local @ rot(a) + position, row vectors."""
    xs, xc = math.sin(a[0]), math.cos(a[0])
    ys, yc = math.sin(a[1]), math.cos(a[1])
    zs, zc = math.sin(a[2]), math.cos(a[2])
    return [[yc * zc, -yc * zs, ys],
            [ys * xs * zc + xc * zs, -xs * ys * zs + xc * zc, -xs * yc],
            [-xc * ys * zc + xs * zs, xc * ys * zs + xs * zc, xc * yc]]


def environments(donor, level):
    """A 0.69d map's sound environments: [(object name, its keys, [mesh, ...])], a mesh
    (geometry index, kind, world centre, rows, half sizes); and the scripted ones' names, left out."""
    project = plain(donor.config(f'projects/{level}/day_tdm/client_project'))
    objects = project['client_objects']
    geometry = {o['guid_path']: o for o in objects if o.get('game_object_type') == 'primitive_geometry'
                and o.get('lib_name') == 'base:sound_environment_geometry'}
    out, scripted = [], []
    for o in objects:
        if o.get('game_object_type') != 'sound_environment':
            continue
        if o['is_scripted']:
            scripted.append(o['name'])
            continue
        if not o['is_enabled']:
            raise SystemExit(f'{level} {o["name"]}: a disabled environment')
        meshes = []
        geometries = {}
        for link in o.get('primitive_geometries', {}).values():
            if link['__removed']:
                continue
            guid = link['path'][0]
            g = geometry[guid]
            index = geometries.setdefault(guid, len(geometries))
            if not g['is_enabled'] or g['is_scripted']:
                raise SystemExit(f'{level} {g["name"]}: a disabled or scripted geometry')
            if any(abs(x) > 1e-6 for x in g['rotation']) or any(abs(x - 1) > 1e-6 for x in g['scale']):
                raise SystemExit(f'{level} {g["name"]}: an object rotation or scale (rot and scale 1 only)')
            for m in g['meshes']:
                rows = rot(m['rotation'])
                for i in range(3):
                    for j in range(3):
                        dot = sum(rows[i][k] * rows[j][k] for k in range(3))
                        if abs(dot - (i == j)) > 1e-5:
                            raise SystemExit(f'{level} {g["name"]}: rows not orthonormal')
                centre = [g['position'][k] + m['position'][k] for k in range(3)]
                kind = m['type']
                if kind not in (0, 1, 2):
                    raise SystemExit(f'{level} {g["name"]}: mesh type {kind}')
                meshes.append((index, kind, centre, rows, [abs(x) for x in m['scale']]))
        out.append((o['name'], o, meshes))
    names = [n for n, _, _ in out]
    if len(set(names)) != len(names):
        raise SystemExit(f'{level}: two environments of one name')
    return out, scripted


def bed(donor, env):
    """An environment's bed as the exe plays it, a looping single sound: (its 0.69d single path or
    None, the 0.69d resource, its samples), or None for an environment without one. A collection
    plays its first sample; a composite (0.69d's Cologne outdoor birds, two random layers of short
    calls) has no single sound that loops, and is left out (None for its single)."""
    path, kind = env.get('ambient_sound', ['', 0])
    if not path or not kind:
        return None
    if kind == RES_SINGLE:
        return path, path, [path]
    if kind == RES_COLLECTION:
        items = collection_items(donor, path)
        if any(i.get('resource_type', RES_SINGLE) != RES_SINGLE for i in items):
            raise SystemExit(f'{path}: a bed collection of other than singles')
        return items[0]['filename'], path, [i['filename'] for i in items]
    if kind == RES_COMPOSITE:
        return None, path, [i['filename'] for i in composite_items(donor, path)]
    raise SystemExit(f'{path}: bed resource type {kind}')
