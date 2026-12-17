#!/usr/bin/env python3
"""pair.py: the A-545's paired-magazine form laid over the packs (docs/notes/paired-magazine.md).

usage: python3 -I pair.py --packs <packs folder> --db <players' resources.db> --game-data <srp-game-data>
                          --clips <live>/animations/single/weapons/srp_reload/wpn_a545
                          --unwrap <weapon-decal-uv's unwrap> --modules <n> <m> --decal-uv <n> <m>
       python3 -I pair.py --edit <players' gameplay/db_static_dictionaries>
       python3 -I pair.py --files <folder> --packs ... --db ... --game-data ... --clips ... --modules <n>
       (numpy)

The A-545 (220) reloads with two magazine bones: `magazin`, the magazine in the gun, and
`magazin1`, the fresh one the right hand brings; its idle clip seats both at one place. Its form
a545_pair (2313) carries a pair on each: two of the A-545's own 30-round magazines side by side,
the spare SHIFT to the gun's right, held by the clamp plates the AK-74's pair wears (the STK2
carbine's, pack weapons-stk2@2) fitted to this magazine. Each pair is authored seated and its bone
bound at the seat: the stock rig binds both magazines beside the gun; skinned by a clip the vertex
lands where it did, and a bind pose (a lying gun, a camouflage's projection) shows the magazines in
place. The rounds on top of the pair in the gun are on bones of their own (ROUNDS: no vertex of the
gun is on either), bound with `magazin`, so patch 206 can sink an empty magazine's rounds into its
shell (second_sights::pose_pair, the rig in the form's data/srp_pair).

  weapon-modules@<m>   the two bodies of the A-545 and of its own paint (a545_newyear2018) again at
                       weapons/remodel_069/<body>_pair/<body>_pair{,_bare}: each magazine surface the
                       pair, a surface pair_coupler_s with the two couplers (material
                       weapons/ak74_tactical_01), the four bones rebound; the form's records of the
                       modules table: the A-545's with the pair's bare body (FORM), the paint's with
                       the paint's pair (PAINTED_FORM); the form's four reload takes and two item clips
                       (../weapons-stk2/paired.py make_a545, of --clips: the players' composed A-545
                       clips, an extracted tree whose root also has the HUD stance, the player's
                       skeleton and hands).
  weapon-decal-uv@<m>  the decal coordinates of the new bodies: the A-545's for its other surfaces,
                       unwrap's for the magazines and the coupler.

--files writes the bodies alone into a folder (at their game paths), for a look before a build.
--edit writes ../content-edit/a545-pair-item-1.json: the form's dictionary row and an
items_compatibility row of the form with every item the A-545 has one with. Prints each pack.json's
sha256 for release/content.tsv.
"""
import argparse
import hashlib
import json
from pathlib import Path
import struct
import subprocess
import sys
import tempfile

import numpy as np

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent / 'weapon-own-camo'), str(HERE.parent / 'content-edit'),
                str(HERE.parent / 'research-mode'), str(HERE.parent / 'battery-hit'), str(HERE.parent / 'weapons-stk2')]
import bcw  # noqa: E402
import clips  # noqa: E402
import content_edit  # noqa: E402
import paired  # noqa: E402
import painted  # noqa: E402
from bipod import bind_entries, box, converted, get, joined, mesh, parts, positions  # noqa: E402

BASE, BASE_NAME = 220, 'a545'
FORM, FORM_NAME = 2313, 'a545_pair'
# The gun's own paint (camo_own_a545_newyear2018) and the record of the modules table that draws
# it on the form: no dictionary item, the form's config names it (data/srp_paints, patch 161
# takes it in the paint's place when it cooks the form wearing the paint).
PAINT, PAINT_BODY = 3266, 'a545_newyear2018'
PAINTED_FORM = 2314
# The gun's bodies (the plain one, its own paint's) and their pairs' names.
BODIES = {'a545': 'a545_pair', 'a545_newyear2018': 'a545_newyear2018_pair'}
FOLDER = 'models/weapons/remodel_069/'
SKELETON = 'animations/skeletons/weapons/a_545/a_545.skeleton'
IDLE = 'animations/single/weapons/a_545/item/stand/3rd_view/idle'
# Each body's two magazine surfaces (the paint's are the plain ones in another material) and the
# bone each is on.
MAGAZINES = {'ak_545x39_plastic_30_round_mag_ak_74m_s': 'magazin',
             'ak_545x39_plastic_30_round_mag_mag2_point_ak_74m_s': 'magazin1',
             'ak_545x39_plastic_30_round_ny18_mag_ak_74m_s': 'magazin',
             'ak_545x39_plastic_30_round_ny18_mag_mag2_point_ak_74m_s': 'magazin1'}
HELD = 'magazin'
# The bones of the rounds of the held pair's first and second magazine.
ROUNDS = ('left_hand_cont', 'right_hand_cont')
SHIFT = np.array([0.044, 0.0, 0.0])   # m: the spare from the first, in the model's space (+x its right)
COUPLER = 'pair_coupler_s'
COUPLER_MATERIAL = 'weapons/ak74_tactical_01'
STK2 = 'weapons-stk2-2'
STK2_MODEL = 'models/weapons/ak74_tactical/ak74_tactical_carbine.skinned_model/render/ak74_01_s/converted_model'
STK2_SHA256 = '71a799d66d076ea3a8dba2fd3e09ec4c9147e0387ea54c4260a9c1e4f7aade93'
CLEAR = 0.0004                         # m: a plate's inner face off the shell
STRIDE = 36
TABLE = 'gameplay/weapon_modules.srpm'
DICTIONARY = 'gameplay/db_static_dictionaries'
EDIT = HERE.parent / 'content-edit' / 'a545-pair-item-1.json'


def rebuilt(rows, triangles, keep):
    """The rows the kept triangles use and those triangles, renumbered."""
    used, remapped = np.unique(triangles[keep].ravel(), return_inverse=True)
    return rows[used], remapped.reshape(-1, 3)


def combined(*pieces):
    rows, triangles, at = [], [], 0
    for r, t in pieces:
        rows.append(r)
        triangles.append(t + at)
        at += len(r)
    return np.concatenate(rows), np.concatenate(triangles)


def placed(rows, points, bone=None):
    out = rows.copy()
    out[:, :12] = np.ascontiguousarray(points, '<f4').view(np.uint8)
    if bone is not None:
        out[:, 12] = bone
    return out


def turned(rows, rotation):
    """`rows` with the tangent frame (normal, tangent, binormal: bytes 16, 20, 24, stored z y x)
    turned by `rotation` (row vectors)."""
    out = rows.copy()
    for at in (16, 20, 24):
        axis = rows[:, at:at + 3][:, ::-1].astype(np.float64) / 127.5 - 1
        axis = axis @ rotation
        axis /= np.maximum(np.linalg.norm(axis, axis=1, keepdims=True), 1e-9)
        out[:, at:at + 3] = np.clip(np.rint((axis[:, ::-1] + 1) * 127.5), 0, 255)
    return out


def matrix(basis, point):
    out = np.eye(4)
    out[:3, :3], out[3, :3] = basis, point
    return out


def binds(data):
    """{bone: its bind matrix} of a bind_pose, in its order (a vertex's bone is its index)."""
    out = {}
    for name, raw in bind_entries(data).items():
        v = struct.unpack_from('<9f', raw, len(name) + 1)
        out[name] = matrix(np.diag(v[6:]) @ clips.rotation(v[3:6]), v[:3])
    return out


def seats(idle, names, skeleton, bind):
    """{magazine bone: its seat}: the model-space translation the idle pose adds to a vertex on it
    (the bone's skin, as the body's own bone carries the gun). Both seat at one place, unturned."""
    tracks, _ = clips.parse_clip(idle)
    local = clips.local_pose(tracks, clips.parse_names(names), 0.0)
    parents = clips.skeleton_parents(skeleton)
    order = []

    def visit(name):
        if name not in order:
            if parents.get(name):
                visit(parents[name])
            order.append(name)
    for name in parents:
        visit(name)
    world = {name: matrix(*pose) for name, pose in clips.world_pose(local, parents, order).items()}
    body = np.linalg.inv(bind['offset']) @ world['offset']
    out = {}
    for bone in sorted(set(MAGAZINES.values())):
        skin = np.linalg.inv(bind[bone]) @ world[bone] @ np.linalg.inv(body)
        assert np.allclose(skin[:3, :3], np.eye(3), atol=1e-5), f'{bone} is turned in the idle pose'
        out[bone] = skin[3, :3]
    return out


def rebound(data, moves):
    """`data`, a bind_pose, with each bone of `moves` bound as (a bone whose bind it takes, a
    model-space translation added to it)."""
    entries = bind_entries(data)
    values = {name: struct.unpack_from('<9f', raw, len(name) + 1) for name, raw in entries.items()}
    for name, (like, offset) in moves.items():
        v = list(values[like])
        v[:3] = (np.array(v[:3], np.float32) + np.array(offset, np.float32)).tolist()
        entries[name] = name.encode() + b'\0' + struct.pack('<9f', *v)
    return struct.pack('<H', len(entries)) + b''.join(entries.values())


def rounds_of(rows, triangles):
    """Which vertices of a magazine are its three rounds (parts of 18 vertices; the shell has 159)."""
    label = parts(rows, triangles)
    sizes = {k: int((label == k).sum()) for k in np.unique(label)}
    assert sorted(sizes.values()) == [18, 18, 18, 159], sizes
    return np.isin(label, [k for k, n in sizes.items() if n == 18]), label


def surface_samples(points, triangles, per=40, seed=1):
    """Points over a mesh's triangles (a fit's target: the vertices alone are sparse)."""
    tri = points[triangles]
    u = np.random.default_rng(seed).random((len(tri), per, 2))
    flip = u.sum(-1) > 1
    u[flip] = 1 - u[flip]
    return (tri[:, None, 0] + u[..., :1] * (tri[:, None, 1] - tri[:, None, 0])
            + u[..., 1:] * (tri[:, None, 2] - tri[:, None, 0])).reshape(-1, 3)


def icp(source, target, rounds=80):
    """The rigid motion (p @ R + t) laying `source` on `target`, each point on its nearest."""
    rotation, offset = np.eye(3), target.mean(0) - source.mean(0)
    for _ in range(rounds):
        moved = source @ rotation + offset
        match = target[((moved[:, None, :] - target[None, :, :]) ** 2).sum(-1).argmin(1)]
        a, b = source - source.mean(0), match - match.mean(0)
        u, _, vt = np.linalg.svd(a.T @ b)
        if np.linalg.det(u @ vt) < 0:
            u[:, -1] *= -1
        rotation = u @ vt
        offset = match.mean(0) - source.mean(0) @ rotation
    return rotation, offset


def coupler(donor, shell, shell_triangles):
    """The STK2 carbine's four clamp plates (two heights, front and back) on this magazine pair, in
    the seated space of `shell` (the first magazine's shell): the motion that best lays the
    carbine's first magazine on `shell` carries the plates; across the span each plate's part over
    a magazine goes over the same part of ours, the part over the gap over our gap (SHIFT's); then
    each plate moves along the gun's axis until its inner face is CLEAR off the shell."""
    rows, _, triangles = mesh(donor)
    rows, triangles = rebuilt(rows, triangles, (rows[triangles, 12] == 3).all(1))
    label = parts(rows, triangles)
    sizes = {k: int((label == k).sum()) for k in np.unique(label)}
    points = positions(rows)
    shells = sorted((k for k, n in sizes.items() if n == 248), key=lambda k: points[label == k, 0].mean())
    assert len(shells) == 2
    plates = [k for k, n in sizes.items() if n in (24, 48)]
    assert sorted(sizes[k] for k in plates) == [24, 24, 48, 48]
    target = surface_samples(shell, shell_triangles)
    rotation, offset = icp(points[label == shells[0]], target)
    moved = points @ rotation + offset
    (a_lo, a_hi), (b_lo, b_hi) = [(moved[label == k, 0].min(), moved[label == k, 0].max()) for k in shells]
    lo, hi = shell[:, 0].min(), shell[:, 0].max()
    moved[:, 0] = np.interp(moved[:, 0], [a_lo - 1, a_lo, a_hi, b_lo, b_hi, b_hi + 1],
                            [lo - 1, lo, hi, lo + SHIFT[0], hi + SHIFT[0], hi + SHIFT[0] + 1])
    moved[:, 1:] += SHIFT[1:] * np.clip((moved[:, :1] - hi) / (SHIFT[0] - (hi - lo)), 0, 1)
    kept, faces = [], []
    for k in plates:
        at = label == k
        plate = moved[at]
        # Over the first magazine, how far the plate's face toward the shell is from the shell
        # along the gun's axis (the shell's samples at the same height and side), the least.
        over = (plate[:, 0] > lo) & (plate[:, 0] < hi)
        front = plate[:, 2].mean() > shell[:, 2].mean()
        gaps = []
        for p in plate[over]:
            band = target[(np.abs(target[:, 1] - p[1]) < .002) & (np.abs(target[:, 0] - p[0]) < .003)]
            if len(band):
                gaps.append(p[2] - band[:, 2].max() if front else band[:, 2].min() - p[2])
        gap = min(gaps)
        plate[:, 2] += (CLEAR - gap) * (1 if front else -1)
        kept.append(placed(turned(rows[at], rotation), plate))
        index = np.full(len(rows), -1)
        index[at] = np.arange(at.sum())
        faces.append(index[triangles[at[triangles].all(1)]])
        print(f'coupler: plate of {sizes[k]} vertices, {"front" if front else "back"}, moved {(CLEAR - gap) * 1000:+.1f} mm',
              flush=True)
    out = combined(*zip(kept, faces))
    rows = out[0].copy()
    rows[:, 13:16] = 0
    rows[:, [23, 27]] = 255
    return rows, out[1]


def pair_surface(rows, triangles, seat, bone, names):
    """A magazine surface as its pair, seated: the first where the magazine sits, the spare SHIFT
    to the right. The held pair's rounds are on ROUNDS' bones."""
    rounds, _ = rounds_of(rows, triangles)
    seated = positions(rows) + seat
    index = names.index(bone)
    held = bone == HELD
    first = placed(rows, seated, index)
    second = placed(rows, seated + SHIFT, index)
    if held:
        first[rounds, 12] = names.index(ROUNDS[0])
        second[rounds, 12] = names.index(ROUNDS[1])
    return combined((first, triangles), (second, triangles))


def properties(data, rows, triangles, name=None):
    info = bcw.loads(data)
    info['source'].update(vertices=len(rows), primitives=len(triangles), indices=int(triangles.size))
    if name:
        info['source']['mesh_name'] = name
    info['bounding_box'] = box(positions(rows))
    return bcw.dump(info)


def bodies(files, idle, skeleton, donor):
    """{game path: bytes} of the pairs' bodies, and their bounding boxes."""
    added = {}
    coupled = None
    for body, pair in BODIES.items():
        old, new = f'{FOLDER}{body}/{body}', f'{FOLDER}{pair}/{pair}'
        for kind in ('', '_bare'):
            src = files / f'{old}{kind}.skinned_model'
            dest = f'{new}{kind}.skinned_model/'
            bind_data = (src / 'render/bind_pose').read_bytes()
            bind = binds(bind_data)
            names = list(bind)
            seat = seats(*idle, skeleton, bind)
            settings = bcw.load(src / 'settings')
            surfaces = settings['lod_hierrarchy']['LOD0']['surfaces']
            mags = [s for s in surfaces if s in MAGAZINES]
            assert sorted(MAGAZINES[s] for s in mags) == ['magazin', 'magazin1'], (body, kind, mags)
            pieces = []
            for surface in mags:
                rows, stride, triangles = mesh((src / f'render/{surface}/converted_model').read_bytes())
                assert stride == STRIDE
                bone = MAGAZINES[surface]
                pair_rows, pair_triangles = pair_surface(rows, triangles, seat[bone], bone, names)
                added[dest + f'render/{surface}/converted_model'] = converted(pair_rows, pair_triangles)
                added[dest + f'render/{surface}/export_properties'] = properties(
                    (src / f'render/{surface}/export_properties').read_bytes(), pair_rows, pair_triangles)
                if bone == HELD and coupled is None:
                    coupled = coupler(donor, *shell_mesh(rows, triangles, seat[bone]))
                pieces.append(bone)
            # Both couplers in one surface: each pair's, on its bone.
            coupler_rows = np.concatenate([placed(coupled[0], positions(coupled[0]), names.index(bone))
                                           for bone in sorted(set(pieces))])
            coupler_triangles = np.concatenate([coupled[1] + i * len(coupled[0]) for i in range(len(set(pieces)))])
            added[dest + f'render/{COUPLER}/converted_model'] = converted(coupler_rows, coupler_triangles)
            template = (src / f'render/{mags[0]}/export_properties').read_bytes()
            added[dest + f'render/{COUPLER}/export_properties'] = properties(
                template, coupler_rows, coupler_triangles, f'|{pair}|{COUPLER}')
            surfaces.append(COUPLER)
            settings['material_settings'][COUPLER] = {'material_name': COUPLER_MATERIAL, 'used_in_portals': False}
            added[dest + 'settings'] = bcw.dump(settings)
            moves = {bone: (bone, seat[bone]) for bone in seat}
            moves.update({r: (HELD, seat[HELD]) for r in ROUNDS})
            added[dest + 'render/bind_pose'] = rebound(bind_data, moves)
            # The model's box: every surface's, and the stock one's (a clip carries the
            # magazines far from their bind).
            overall = bcw.load(src / 'render/export_properties')
            points = []
            for surface in surfaces:
                data = added.get(dest + f'render/{surface}/converted_model') or \
                    (src / f'render/{surface}/converted_model').read_bytes()
                points.append(positions(mesh(data)[0]))
            overall['bounding_box'] = joined(overall['bounding_box'], box(np.concatenate(points)))
            added[dest + 'render/export_properties'] = bcw.dump(overall)
            for path in sorted(src.rglob('*')):
                leaf = path.relative_to(src).as_posix()
                if path.is_file() and dest + leaf not in added:
                    added[dest + leaf] = path.read_bytes()
    return added


def shell_mesh(rows, triangles, seat):
    """The magazine's shell alone, seated: (points, triangles)."""
    rounds, _ = rounds_of(rows, triangles)
    keep = ~rounds[triangles].any(1)
    used, remapped = np.unique(triangles[keep].ravel(), return_inverse=True)
    return positions(rows)[used] + seat, remapped.reshape(-1, 3)


IDLE_SHA256 = 'acde13ecf9247fdb7b0bebf6007fc57d4a5427a67f16afdf5fce38560c9e5ba6'
SKELETON_SHA256 = 'cf4e4390cc51190795d02a56fa1a9f0a29aebd450467c6877927dbdb411bcf02'


def inputs(args):
    src = args.packs / f'weapon-modules-{args.modules[0]}'
    idle = get(args.game_data, args.db, [IDLE + '.b-spline', IDLE + '.bones_names', SKELETON])
    for path, sha in [(IDLE + '.b-spline', IDLE_SHA256), (SKELETON, SKELETON_SHA256)]:
        assert hashlib.sha256(idle[path]).hexdigest() == sha, f'another {path}'
    donor = (args.packs / STK2 / 'files' / STK2_MODEL).read_bytes()
    assert hashlib.sha256(donor).hexdigest() == STK2_SHA256, 'another STK2 carbine'
    return src, (idle[IDLE + '.b-spline'], idle[IDLE + '.bones_names']), idle[SKELETON], donor


def files_only(args):
    src, idle, skeleton, donor = inputs(args)
    made = bodies(src / 'files', idle, skeleton, donor)
    if args.clips:
        made.update(paired.make_a545(args.clips))
    for path, data in made.items():
        target = args.files / path
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_bytes(data)
    print(f'{args.files}: the pairs\' bodies')


def unwrapped(unwrap, data, work):
    source, target = work / 'surface', work / 'surface.uv'
    source.write_bytes(data)
    subprocess.run([unwrap, source, target], check=True, stdout=subprocess.DEVNULL)
    return target.read_bytes()


def build(args):
    src, idle, skeleton, donor = inputs(args)
    files = src / 'files'
    record = json.loads(src.with_suffix('.modules-069d.json').read_text())
    added = bodies(files, idle, skeleton, donor)
    added.update(paired.make_a545(args.clips))
    table = (files / TABLE).read_bytes()
    for name, base, dict_id in [(FORM_NAME, BASE_NAME, FORM), (BODIES[PAINT_BODY], PAINT_BODY, PAINTED_FORM)]:
        gun = dict(record['guns'][base])
        pair = BODIES[base]
        for key in ('model', 'bare'):
            assert gun[key].startswith(f'weapons/remodel_069/{base}/{base}'), gun[key]
            gun[key] = f'weapons/remodel_069/{pair}/{pair}' + gun[key][len(f'weapons/remodel_069/{base}/{base}'):]
        record['guns'][pair] = gun
        owner = BASE if base == BASE_NAME else PAINT
        table = painted.alias(table, owner, dict_id, gun['bare'])
    record.setdefault('forms', {})[FORM_NAME] = [FORM, BASE_NAME]
    record.setdefault('form_paints', {})[BODIES[PAINT_BODY]] = [PAINTED_FORM, PAINT, FORM_NAME]
    record['table_bytes'] = len(table)
    record['files'] += len(added)
    decals = args.packs / f'weapon-decal-uv-{args.decal_uv[0]}'
    destinations = [f'weapon-modules-{args.modules[1]}', f'weapon-modules-{args.modules[1]}.modules-069d.json',
                    f'weapon-decal-uv-{args.decal_uv[1]}']
    for dest in destinations:
        if (args.packs / dest).exists():
            raise FileExistsError(args.packs / dest)
    note = (f"the A-545's paired-magazine form ({FORM_NAME}, {FORM}; scripts/weapon-modules/pair.py): the A-545's "
            f"and its own paint's two bodies again with a pair on each magazine bone, the STK2 clamp plates between, "
            f"their records of the modules table ({FORM}, and {PAINTED_FORM} for the paint on the form) and its "
            f"reload clips ({paired.A545_ROOT})")
    with tempfile.TemporaryDirectory(dir=args.packs) as stage:
        work = Path(stage)
        mods, uv = work / destinations[0], work / destinations[2]
        pack = painted.advance(src, mods, added, {TABLE: table}, note)
        (mods / 'pack.json').write_text(json.dumps(pack, indent=2) + '\n')
        (work / destinations[1]).write_text(json.dumps(record, indent=2) + '\n')
        ops = {op['path']: op for op in json.loads((decals / 'pack.json').read_text())['operations']}
        charts, charted = {}, {}
        for body, pair in BODIES.items():
            old, new = f'{FOLDER}{body}/{body}', f'{FOLDER}{pair}/{pair}'
            for path, op in ops.items():
                if path.startswith(old + '.') or path.startswith(old + '_bare.'):
                    moved = new + path[len(old):]
                    # A file made anew (a magazine, its properties): its coordinates are unwrap's, below.
                    if not (files / path).is_file() or added[moved] != (files / path).read_bytes():
                        continue
                    charts[moved] = dict(op, path=moved)
                    charted[moved] = (decals / 'files' / path).read_bytes()
        for path, data in sorted(added.items()):
            surface = path.rsplit('/', 2)[-2]
            if path.endswith('/converted_model') and (surface in MAGAZINES or surface == COUPLER):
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
        uv_pack = painted.advance(decals, uv, charted, {}, f"the decal coordinates of the A-545's paired form "
                                  f"(weapon-modules@{args.modules[1]})")
        for op in uv_pack['operations']:
            if op['path'] in charts:
                op.update(charts[op['path']])
                if op['op'] == 'replace_file':
                    have = hashlib.sha256((mods / 'files' / op['path']).read_bytes()).hexdigest()
                    assert have == op['base_sha256'], op['path']
        (uv / 'pack.json').write_text(json.dumps(uv_pack, indent=2) + '\n')
        for dest in (mods, uv):
            print(f"{dest.name}\t{hashlib.sha256((dest / 'pack.json').read_bytes()).hexdigest()}")
        for dest in destinations:
            (work / dest).rename(args.packs / dest)


def edit(dictionary):
    """a545-pair-item-1.json of the players' dictionary: the form's row, made like the A-545's, and
    the twin of each items_compatibility row of the A-545 (its rounds, scopes, devices, grips, paint)."""
    d = bcw.load(dictionary)
    entries = sorted(e['dict_id'] for e in d['items_dict'])
    assert FORM not in entries and PAINTED_FORM not in entries
    before = max(i for i in entries if i < FORM)
    rows = []
    for key, row in sorted(d['items_compatibility'].items()):
        if BASE not in (row['first_item'], row['second_item']):
            continue
        other = row['second_item'] if row['first_item'] == BASE else row['first_item']
        value = {'first_item': FORM if row['first_item'] == BASE else other,
                 'second_item': FORM if row['second_item'] == BASE else other}
        rows.append({'files': [DICTIONARY], 'table': 'items_compatibility',
                     'key': f'compatibility_{other}{FORM:05d}', 'value': value})
    assert len({r['key'] for r in rows}) == len(rows) and not {r['key'] for r in rows} & set(d['items_compatibility'])
    out = {
        '_about': (f"The A-545's paired-magazine form, {FORM_NAME} ({FORM}; docs/notes/paired-magazine.md): its "
                   f"dictionary row, made like the A-545's, its config the A-545's made at the manifest's end "
                   f"(a545-pair-config-1.json); an items_compatibility row of it with each of the {len(rows)} items "
                   f"the A-545 has one with (its ammunition, scopes, muzzle devices, grips, its own paint), so what "
                   f"the A-545 wears and loads the form does (made by scripts/weapon-modules/pair.py --edit)."),
        'add_entry': [{'files': DICTIONARY, 'list': 'items_dict', 'after': {'dict_id': before}, 'like': {'dict_id': BASE},
                       'values': {'dict_id': FORM, 'name': FORM_NAME,
                                  'cfg_name': f'gameplay/items/weapons/forms/wpn_{FORM_NAME}.options'}}],
        'add_value': rows,
    }
    EDIT.write_text(json.dumps(out, indent=1, ensure_ascii=False) + '\n')
    print(f'{EDIT.name}: {len(rows)} compatibility rows')


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument('--edit', type=Path)
    ap.add_argument('--files', type=Path)
    ap.add_argument('--db')
    ap.add_argument('--game-data')
    ap.add_argument('--unwrap', type=Path)
    ap.add_argument('--clips', type=Path)
    ap.add_argument('--packs', type=Path)
    ap.add_argument('--modules', nargs='+')
    ap.add_argument('--decal-uv', nargs=2)
    args = ap.parse_args()
    if args.edit:
        edit(args.edit)
    elif args.files:
        files_only(args)
    else:
        build(args)


if __name__ == '__main__':
    main()
