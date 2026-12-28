#!/usr/bin/env python3
"""Build the AK-74, its body variants and separate optic from PR #2353's corrected weapons-stk2@2 donor.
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
from modules import Table, SCOPE, SCOPE_ID, SCOPE_MODEL

sys.path.append(str(Path(__file__).resolve().parents[3] / 'release'))
import pack_manifest  # noqa: E402

DONOR = '0ff3a24ba957d680c5fd26251d0f8664299cb2c06666473aa8522f6c5766c568'
SOURCE = json.loads((HERE / 'guns.json').read_text())
LONG, SHORT = (SOURCE['guns'][k] for k in ('ak74_tactical', 'ak74_tactical_carbine'))
# Each combination has its own cooked model. Only the barrel changes
# the front locators. The alternate stock uses the other donor's rear surface.
GUNS = {name + suffix: dict(front, id=start+i, paired=i % 2 == 1,
                            bipod='_bipod' in suffix, stock=suffix.endswith('_stock'))
        for start, suffix in [(2296, ''), (2301, '_bipod'), (2305, '_stock'), (2309, '_bipod_stock')]
        for i, (name, front) in enumerate([
            ('ak74_tactical', SHORT), ('ak74_tactical_pair', SHORT),
            ('ak74_tactical_long', LONG), ('ak74_tactical_long_pair', LONG)])}


def subset(rows, triangles, keep):
    used, remapped = np.unique(triangles[keep].ravel(), return_inverse=True)
    return rows[used], remapped.reshape(-1, 3)


def join(a, b):
    rows, faces = a
    more, extra = b
    return np.concatenate((rows, more)), np.concatenate((faces, extra + len(rows)))


def recess(single):
    """Replace the donor's flat top and low-detail decal with an inset surface
    and a separate, hideable gold detail. All UVs use the original atlas.
    """
    rows, faces = single
    pos = mesh.positions(rows) * 1000.
    # Perimeter in winding order, including the corners of the chamfer.
    outline = [140, 141, 146, 147, 152, 151, 149, 150, 148, 145, 143, 142]
    cap = np.isin(faces, outline).all(1)
    assert cap.sum() == 10 and (faces.max(1) >= 410).sum() == 30
    body = subset(rows, faces, ~cap & (faces.max(1) < 410))
    vertices, triangles = [], []

    def facet(points, tex, bone, normals=None):
        p = np.array(points, float)
        v = np.tile(rows[145], (len(p), 1))
        v[:, :12] = (p / 1000).astype('<f4').view(np.uint8)
        v[:, 12] = bone
        v[:, 28:] = np.ascontiguousarray(tex, '<f4').view(np.uint8)
        e, f = p[1] - p[0], p[-1] - p[0]
        n = np.tile(np.cross(e, f), (len(p), 1)) if normals is None else np.array(normals)
        n /= np.linalg.norm(n, axis=1, keepdims=True)
        tangent = e - (n @ e)[:, None] * n
        tangent /= np.linalg.norm(tangent, axis=1, keepdims=True)
        for at, axes in [(16, n), (20, tangent), (24, np.cross(n, tangent))]:
            v[:, at:at+3] = np.clip(np.rint((axes[:, ::-1]+1)*127.5), 0, 255)
        index = len(vertices)
        vertices.extend(v)
        for i in range(1, len(p)-1):
            triangles.append((index, index+i, index+i+1))

    # Layered rim, side highlights and shadowed inner walls. The bevel
    # follows the original boundary exactly so no slit shows in closeup.
    outside = pos[outline].astype(float)
    ring = outside
    for sx, sz, height, uv in [(.93, .98, 14., (.34, .569)),
                                (.74, .91, 14., (.315, .968)),
                                (.68, .87, 12.9, (.34, .569)),
                                (.66, .86, 4., (.952, .598)),
                                (.60, .82, 3.2, (.238, .288))]:
        inner = (outside - [-.9, 0, 138]) * [sx, 0, sz] + [-.9, height, 138]
        for j in range(len(ring)):
            u, v = uv
            du = min(.004, np.linalg.norm(ring[j]-ring[j-1]) * .00035)
            facet([ring[j-1], ring[j], inner[j], inner[j-1]],
                  [(u-du,v-.002), (u+du,v-.002), (u+du,v+.002), (u-du,v+.002)], 3)
        ring = inner
    center = ring.mean(0)
    for j in range(len(ring)):
        points = np.array([ring[j-1], ring[j], center])
        facet(points, (points[:, [0,2]]-center[[0,2]]) * .00016 + [.952,.598], 3)

    # A smooth silhouette sampled along the donor island. Bone 8 has no
    # other geometry. The copy uses the equally unweighted root bone.
    angle = np.linspace(0, 2*np.pi, 17)
    normals = np.column_stack((np.cos(angle), np.sin(angle), np.zeros_like(angle)))
    last = None
    for z, radius, u in [(109,4.35,.689), (109.7,4.95,.691), (111,4.95,.694),
                         (111.6,4.46,.696), (112.4,4.46,.698), (113,4.88,.700),
                         (139,4.42,.767), (142.4,3.18,.777), (149,3,.795),
                         (154.7,1.94,.810), (160.8,.24,.827)]:
        points = normals * radius + [-1.4, 10.1, z]
        tex = np.column_stack((np.full(len(angle), u), .557 - np.cos(angle)*.010))
        if last is None:
            facet(points[-2::-1], [.675,.558] + points[-2::-1,:2]*.0008, 8)
        else:
            prev, old = last
            for j in range(16):
                a, b = normals[j:j+2]
                facet([prev[j], prev[j+1], points[j+1], points[j]],
                      [old[j], old[j+1], tex[j+1], tex[j]], 8, [a,b,b,a])
        last = points, tex
    facet(points[:-1], [.827,.557] + points[:-1,:2]*.00015, 8)
    unique, index = np.unique(np.array(vertices), axis=0, return_inverse=True)
    return join(body, (unique, index.reshape(-1)[np.array(triangles)]))


def profile(rows):
    """Clear the supporting glove through both poses. Blend the change
    down the curved body and keep the bottom and its existing UVs intact.
    """
    result = rows.copy()
    p = mesh.positions(rows).copy()
    y, z = p[:, 1], p[:, 2]
    y0 = np.array([-.16, -.09, -.055, -.03, -.01, .012])
    dz = np.array([0, .016, .026, .025, .016, .009])
    shift = np.interp(y, y0, dz)
    z -= shift * (.49 + .51 * np.clip((z-.108)/.062, 0, 1))
    # Transform the tangent frame with the same local slope as the surface.
    slope = np.r_[0, np.diff(dz)/np.diff(y0), 0][np.searchsorted(y0, y)]
    orig = mesh.positions(rows)[:, 2]
    dy = -slope * (.49 + .51 * np.clip((orig-.108)/.062, 0, 1))
    scale = 1 - np.where((orig > .108) & (orig < .17), .51/.062 * shift, 0)
    for at in (16, 20, 24):
        axis = rows[:, at:at+3].astype(float) / 127.5 - 1
        if at == 16:
            axis[:, 0] /= scale
            axis[:, 1] -= dy * axis[:, 0]
        else:
            axis[:, 0] = axis[:, 0] * scale + axis[:, 1] * dy
        axis /= np.linalg.norm(axis, axis=1, keepdims=True)
        result[:, at:at+3] = np.clip(np.rint((axis+1)*127.5), 0, 255)
    result[:, :12] = p.astype('<f4').view(np.uint8)
    return result


def paired_body(single, coupled):
    """Two parallel copies of the original single and the donor's two bands.
    A lateral slide changes the silhouette on both sides of the rig.
    """
    from paired import TRAVEL, STAGGER
    rows, triangles = coupled
    labels = mesh.parts(rows, triangles)
    bands = np.isin(labels, [k for k in np.unique(labels) if (labels == k).sum() in (24, 48)])
    band, faces = subset(rows, triangles, bands[triangles].all(1))
    assert len(band) == 144
    shell, indices = recess(single)
    shell = profile(shell)
    spare = shell.copy()
    spare[spare[:, 12] == 8, 12] = 0
    positions = mesh.positions(spare).copy()
    positions += [TRAVEL, 0, STAGGER]
    spare[:, :12] = positions.astype('<f4').view(np.uint8)
    points = mesh.positions(profile(band)).copy()
    x = points[:, 0]
    x[:] = (x - .014) * ((TRAVEL + .021) / .054) + TRAVEL * .5
    points[:, 2] += STAGGER * np.clip(x / TRAVEL, 0, 1)
    band[:, :12] = points.astype('<f4').view(np.uint8)
    return join(join((shell, indices), (spare, indices)), (band, faces))


def bipod_source(folder):
    """The nine matching islands of the supplied tir3's second surface.
    Keep the donor UVs on ak74_02 and the placement in its source frame.
    """
    path = folder / 'render/ak74_02_s'
    vb, ib = [(path / leaf).read_bytes() for leaf in ('vertices', 'indices')]
    assert sha256(vb).hexdigest() == '7d1cac895ac7bf10647cf19e2dd0a07053b80894afb164b9fb63470f58daaa8d'
    assert sha256(ib).hexdigest() == 'e7c3c366fde3fddce41482787f2e1a4cb7023719e098c22793c09378e2e3942c'
    return static_source(vb, ib)


def static_source(vb, ib):
    vertices = np.frombuffer(vb, '<f4', offset=4).reshape(-1, 14)
    triangles = np.frombuffer(ib, '<u2', offset=4).reshape(-1, 3)
    raw = np.zeros((len(vertices), 36), np.uint8)
    raw[:, :12] = vertices[:, :3].copy().view(np.uint8)
    raw[:, 12] = 1
    for i, at in enumerate((16, 20, 24)):
        axes = vertices[:, 3+i*3:6+i*3]
        axes = axes / np.maximum(np.linalg.norm(axes, axis=1, keepdims=True), 1e-12)
        raw[:, at:at+3] = np.clip(np.floor((axes[:, ::-1]+1)*127.5), 0, 255)
        raw[:, at+3] = 127 if i == 0 else 255
    raw[:, 28:36] = vertices[:, 12:].copy().view(np.uint8)
    return raw, triangles


def legs(folder):
    raw, triangles = bipod_source(folder)
    selected = mesh.positions(raw)[:, 2] > .32
    assert (selected[triangles].all(1) == selected[triangles].any(1)).all()
    result = subset(raw, triangles, selected[triangles].all(1))
    assert len(result[0]) == 346
    return result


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
            [('bare', ~(tip | sights | rail)), ('sights', sights), ('rail', rail), ('tip', tip)]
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


def scope(folder, files, out, table, record):
    """Use the supplied fifth surface in both views. Only its shell gets
    the metal shader. The two glass discs need separate, radial lens UVs.
    """
    src = folder / 'render/ak74_05_s'
    vb, ib = [(src / leaf).read_bytes() for leaf in ('vertices', 'indices')]
    assert sha256(vb).hexdigest() == 'dd1dea25dd4c7b67f9d0063f6d7bec89305ec17cb6266667c28a8e15785d8a64'
    assert sha256(ib).hexdigest() == '1c14bcd07fa13f4ef634375620d2c8a1ff8e2f7e1849638a4b792f8be9818848'
    rows, faces = static_source(vb, ib)
    labels = mesh.parts(rows, faces)
    points = mesh.positions(rows)
    origin = np.array([-.00010015, .09347, .0714])
    axis_y = .13060975
    # The donor's bottom piece is offset towards the rear, past the end
    # of several shorter carriers. Centre just that connected island
    # under the two rings, preserving the lens, shell and camera frames.
    foot = labels == labels[points[:, 1].argmin()]
    assert foot.sum() == 60
    z = points[foot, 2]
    points[foot, 2] += origin[2] - (z.min() + z.max()) / 2
    rows[foot, :12] = points[foot].astype('<f4').view(np.uint8)
    glass = np.zeros(len(rows), dtype=bool)
    for label in np.unique(labels):
        at = labels == label
        if at.sum() != 17:
            continue
        glass |= at
        xy = points[at, :2] - [origin[0], axis_y]
        uv = .5 + xy * [.405, -.405] / np.linalg.norm(xy, axis=1).max()
        rows[at, 28:] = uv.astype('<f4').view(np.uint8)
    assert glass.sum() == 34
    lenses = glass[faces].all(1)
    assert lenses.sum() == 32
    shell = 'ak74_05_s'
    lens = 'scope_lense_3p_s'
    idle = {shell: subset(rows, faces, ~lenses), lens: subset(rows, faces, lenses)}
    reference = 'leupold_3_7x4x8_scope'
    profile = record['optics'][reference]
    template = files / ('models/' + profile['idle_model'] + '.model')
    materials = bcw.load(template / 'settings')['material_settings']
    materials[shell] = dict(material_name='weapons/ak74_tactical_05', used_in_portals=False)
    static_part(out, SCOPE_MODEL, template, idle, materials, origin)

    # In the aimed view use the annular rear mesh only. The game supplies
    # a transparent first-person lens, crosshair and lit centre as separate
    # surfaces. Transform all three and the eye together to preserve the
    # profile's projection, and place the lens just inside the rear rim.
    at = (points[faces, 2] < -.04).all(1) & ~lenses
    aimed = {shell: subset(rows, faces, at)}
    template = files / ('models/' + profile['aimed_model'] + '.model')
    materials.update(bcw.load(template / 'settings')['material_settings'])
    scale = .01156 / .01857
    centre = np.array([0., .019271, -.12169])
    target = np.array([0., axis_y - origin[1], -.04039 - origin[2]])
    for name in ('scope_lense_1p_s', 'scope_aimgrid_s', 'scope_reddot_s'):
        vertices, stride, tris = mesh.mesh((template / 'render' / name / 'converted_model').read_bytes())
        assert stride == 28
        v = np.zeros((len(vertices), 36), np.uint8)
        xyz = (mesh.positions(vertices) - centre) * scale + target + origin
        v[:, :12] = xyz.astype('<f4').view(np.uint8)
        v[:, 12] = 1
        v[:, 16:28] = vertices[:, 12:24]
        v[:, 28:] = vertices[:, 24:].copy().view('<f2').astype('<f4').view(np.uint8)
        aimed[name] = v, tris
    static_part(out, SCOPE_MODEL + '_aim', template, aimed, materials, origin)
    table.add_scope(target + (np.array([0., .019271, -.21061]) - centre) * scale, record, reference)
    record['stk2_optic'] = dict(module=SCOPE, dict=SCOPE_ID, idle_model=SCOPE_MODEL, aimed_model=SCOPE_MODEL + '_aim')


def bodies(donor, files, name, spec, out, table, record, bipod):
    def source(body):
        return donor / ('models/' + body['model'] + '.skinned_model')

    src = source(SHORT)
    front = source(spec)
    mag = source(LONG)
    base = files / 'models/weapons/remodel_069/ak_74m/ak_74m.skinned_model'
    for leaf in ('skeleton', 'render/bind_pose'):
        assert (src / leaf).read_bytes() == (base / leaf).read_bytes() == (mag / leaf).read_bytes(), leaf
    model = f'weapons/remodel_069/{name}/{name}'
    whole = f'models/{model}.skinned_model/'
    bare = f'models/{model}_bare.skinned_model/'
    settings = bcw.load(src / 'settings')
    assert settings == bcw.load(mag / 'settings')
    props = bcw.load(front / 'render/export_properties')
    aim, = [loc for loc in props['locators'] if loc['name'] == 'aim']
    parts = {key: {} for key in ('bare', 'rail', 'sights', 'tip')}
    for path in sorted(src.rglob('*')):
        if path.is_file():
            leaf = path.relative_to(src).as_posix()
            if leaf.startswith('render/ak74_03_s/') or leaf == 'render/export_properties':
                path = front / leaf
            elif spec['stock'] and leaf.startswith('render/ak74_06_s/'):
                path = mag / leaf
            data = path.read_bytes()
            if path.name == 'converted_model':
                # The old donor repeats the bone and stores fractional UVs
                # in bytes the one-weight shader leaves for the decal atlas.
                rows, stride, tris = mesh.mesh(data)
                assert stride == 36 and (rows[:, 12:16] == rows[:, 12:13]).all()
                if leaf == 'render/ak74_01_s/converted_model':
                    # The two donors share the atlas and magazine bone. Preserve
                    # every other island, including the receiver and rear sight.
                    other, _, faces = mesh.mesh((mag / leaf).read_bytes())
                    body, fixed = subset(rows, tris, (rows[tris, 12] != 3).all(1))
                    moving, loose = subset(other, faces, (other[faces, 12] == 3).all(1))
                    assert len(moving) == 436
                    if spec['paired']:
                        coupled = subset(rows, tris, (rows[tris, 12] == 3).all(1))
                        moving, loose = paired_body((moving, loose), coupled)
                    rows, tris = join((body, fixed), (moving, loose))
                if spec['bipod'] and leaf == 'render/ak74_02_s/converted_model':
                    rows, tris = join((rows, tris), bipod)
                rows = rows.copy()
                rows[:, 13:16] = 0
                rows[:, [23, 27]] = 255
                data = mesh.converted(rows, tris)
            out[whole + leaf] = data
            if leaf in ('skeleton', 'render/bind_pose', 'render/export_properties'):
                out[bare + leaf] = out[whole + leaf]
    for surface in settings['material_settings']:
        leaf = f'render/{surface}/converted_model'
        rows, _, tris = mesh.mesh(out[whole + leaf])
        prop = leaf.replace('converted_model', 'export_properties')
        pieces = split(surface, out[whole + leaf], spec)
        # With an empty kit the renderer uses the whole model. It must
        # match the bare body plus stock sights, with no scope carrier.
        if 'rail' in pieces:
            assert set(pieces) == {'rail', 'bare'}
            rows, tris = pieces['bare']
            out[whole + leaf] = mesh.converted(rows, tris)
        info = bcw.loads(out[whole + prop])
        info['source'].update(vertices=len(rows), primitives=len(tris), indices=tris.size)
        info['bounding_box'] = mesh.box(mesh.positions(rows))
        info['bounding_sphere'] = bounds(mesh.positions(rows))[1]
        out[whole + prop] = bcw.dump(info)
        for key, piece in pieces.items():
            parts[key][surface] = piece
    for surface, (rows, tris) in parts['bare'].items():
        leaf = f'render/{surface}/'
        out[bare + leaf + 'converted_model'] = mesh.converted(rows, tris)
        props = bcw.loads(out[whole + leaf + 'export_properties'])
        props['source'].update(vertices=len(rows), primitives=len(tris), indices=tris.size)
        props['bounding_box'] = mesh.box(mesh.positions(rows))
        props['bounding_sphere'] = bounds(mesh.positions(rows))[1]
        out[bare + leaf + 'export_properties'] = bcw.dump(props)
    materials = settings['material_settings']
    settings['lod_hierrarchy']['LOD0']['surfaces'] = sorted(parts['bare'])
    settings['material_settings'] = {s: materials[s] for s in parts['bare']}
    out[bare + 'settings'] = bcw.dump(settings)

    for prefix in (whole, bare):
        overall = bcw.loads(out[prefix + 'render/export_properties'])
        points = np.concatenate([mesh.positions(mesh.mesh(blob)[0]) for path, blob in out.items()
                                 if path.startswith(prefix) and path.endswith('/converted_model')])
        overall['bounding_box'] = mesh.box(points)
        out[prefix + 'render/export_properties'] = bcw.dump(overall)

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


def material(donor, live, stem):
    # Use the remodel's shader switches instead of the donor's old Vityaz
    # specular-power lookup. Retain the original UV-matched texture sets.
    name = stem.replace('_tactical', '')
    kind = 'metal' if name == 'ak74_05' else SOURCE['textures']['sets'][name]
    name = 'ak_74m_stock_plastic' if kind == 'plastic' else 'ak_74m'
    base = bcw.load(live / f'material_instances/weapons/assault/ak_74m/{name}.material')
    shader = base['material']['g_stage']['effect']
    old = bcw.load(donor)['material']['g_stage']['effect']
    for key in ('texture_diffuse', 'texture_normal', 'texture_fresnel', 'texture_roughness'):
        shader[key]['value'] = old[key]['value'].replace(donor.stem, stem)
    # Keep the worn areas in the donor maps. A roughness floor prevents
    # the dark texels from turning into mirror highlights in direct light.
    plastic = kind == 'plastic'
    shader['constant_roughness_min']['value'] = .54 if plastic else .42
    shader['constant_roughness_max']['value'] = .85 if plastic else .78
    shader['constant_fresnel_max']['value'] = .085 if plastic else .16
    # Finer, quieter native microdetail in the foreground camera.
    shader['tile_detail_normal']['value'] = 16
    shader['scale_detail_normal']['value'] = .30 if plastic else .35
    shader['constant_specular_color_multiplier']['value'] = (.42, .42, .42)
    return bcw.dump(base)


def closeup_maps(source, dest, textures, magick):
    """Build the close-up surfaces directly from the supplied source art.
    Filter before block compression. Preserve the donor's material ranges
    and use one value for equal specular texels instead of ranking ties.
    """
    from PIL import Image
    from donor import write_dds
    for name in [*SOURCE['textures']['sets'], 'ak74_05']:
        base = name.replace('ak74', 'ak74_tactical')
        folder = Path('files/textures') / SOURCE['textures']['folder']

        def sample(suffix, mode):
            with Image.open(textures / f'{name}{suffix}.tga') as src:
                assert src.size == (1024, 1024)
                return src.convert(mode).resize((2048, 2048), Image.Resampling.LANCZOS)

        output = dest / folder
        write_dds(magick, sample('', 'RGB'), output / f'{base}.dds', 'dxt1', 1)
        normal = np.asarray(sample('_nmap', 'RGB'))
        packed = np.zeros((*normal.shape[:2], 4), np.uint8)
        packed[..., 1], packed[..., 3] = normal[..., 1], normal[..., 0]
        write_dds(magick, Image.fromarray(packed), output / f'{base}_nmap.dds', 'dxt5', 0)
        spec = np.asarray(sample('_spec', 'L'))
        hist = np.bincount(spec.ravel(), minlength=256)
        rank = (hist.cumsum() - hist*.5) / spec.size
        for suffix in ('fmap', 'smap'):
            leaf = f'{base}_{suffix}.dds'
            # Surface 05 has its own source art but no cooked reference.
            # Match the tonal range of the adjacent metal surface.
            with Image.open(source / folder / leaf.replace('tactical_05', 'tactical_04')) as previous:
                ref = np.asarray(previous.convert('L'))
            ramp = np.quantile(ref, rank).round().astype(np.uint8)
            write_dds(magick, Image.fromarray(ramp[spec]).convert('RGB'), output / leaf, 'dxt1', 0)


def assets(src, dest, live, clips, textures, magick):
    """Keep the corrected textures, materials and atlas cells. Build all configs from current data."""
    pack = json.loads((src / 'pack.json').read_bytes())
    pack.update(version=dest.name.split('-')[-1], description='AK-74 materials, paired reload clips and lobby icons')
    pack.pop('notes', None)
    ops = [op for op in pack['operations'] if op['op'] == 'atlas_icons_add' or
           op.get('path', '').startswith(('textures/', 'material_instances/'))]
    ops += [dict(op, path=op['path'].replace('tactical_04', 'tactical_05'))
            for op in ops if 'tactical_04' in op.get('path', '')]
    for op in ops:
        if op['op'] == 'add_file':
            path = Path('files') / op['path']
            original = src / str(path).replace('tactical_05', 'tactical_04')
            (dest / path).parent.mkdir(exist_ok=True, parents=True)
            if path.suffix == '.material':
                (dest / path).write_bytes(material(original, live, path.stem))
            elif path.suffix != '.dds':
                shutil.copyfile(original, dest / path)
    closeup_maps(src, dest, textures, magick)
    from paired import make
    for leaf, data in make(clips).items():
        path = dest / 'files' / leaf
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(data)
        ops.append({'op': 'add_file', 'path': leaf})
    shutil.copytree(src / 'icons', dest / 'icons')
    pack['operations'] = ops
    return pack


def build(args):
    packs = args.packs
    donor = packs / 'weapons-stk2-2'
    assert pack_manifest.known_as((donor / 'pack.json').read_bytes(), DONOR)
    src = packs / f'weapon-modules-{args.modules[0]}'
    decals_src = packs / f'weapon-decal-uv-{args.decal_uv[0]}'
    record = json.loads(src.with_suffix('.modules-069d.json').read_text())
    table = Table((src / 'files' / mesh.TABLE).read_bytes(), record['guns']['ak_74m']['plan']['fits'])
    added = {}
    scope(args.tir3, src / 'files', added, table, record)
    bipod = legs(args.tir3)
    for name, spec in GUNS.items():
        bodies(donor / 'files', src / 'files', name, spec, added, table, record, bipod)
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
        note = 'AK-74 module combinations, stock parts and fits (scripts/weapons-stk2/build.py)'
        manifests = {art: assets(donor, art, src / 'files', args.clips, args.textures, args.magick),
                     mods: painted.advance(src, mods, added, {mesh.TABLE: data}, note),
                     uv: painted.advance(decals_src, uv, charts, {}, f'STK2 forms of {mods.name}')}
        for op in manifests[uv]['operations']:
            if op['path'] in charts:
                op.update(op='replace_file', base_sha256=sha256(added[op['path']]).hexdigest())
        sidecar.write_text(json.dumps(record, indent=2) + '\n')
        for dest, pack in manifests.items():
            path = dest / 'pack.json'
            path.write_text(json.dumps(pack, indent=2) + '\n')
            pack_manifest.seal(dest)
            print(f"{pack['id']}@{pack['version']}\t{sha256(path.read_bytes()).hexdigest()}")
        for path in (*manifests, sidecar):
            path.rename(packs / path.name)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--packs', type=Path, required=True)
    parser.add_argument('--modules', nargs=2, required=True)
    parser.add_argument('--decal-uv', nargs=2, required=True)
    parser.add_argument('--assets', required=True)
    parser.add_argument('--textures', type=Path, required=True, help='STK2 source texture folder')
    parser.add_argument('--magick', default='magick')
    parser.add_argument('--clips', type=Path, required=True, help='composed AK-74M reload clips')
    parser.add_argument('--tir3', type=Path, required=True, help='extracted STK2 ak74_4tir3.model')
    parser.add_argument('--unwrap', type=Path, required=True)
    build(parser.parse_args())
