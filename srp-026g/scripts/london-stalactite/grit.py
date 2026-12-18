"""Separate the buried sand banks from London's outdoor terrain for shading."""
from collections import Counter
from math import dist
import struct

import bcw
from blackout import PORTS
from garage import ROOT
from lift import MESH, PROPS, decode, encode

TERRAIN = 'models/ported/{}/level/09/terrain/terrain_all.model/'
# Packed vertex stride, vertices and triangles in the underground islands.
SAND = {'sand_base_s': (28, 955, 1602), 'sand_base_aref_s_vc': (32, 133, 129)}


def sand(port, original_surface):
    return f'{ROOT}{port}_{original_surface}'


def point(vertex):
    return struct.unpack_from('<3f', vertex)


def underground(vertices, faces):
    # The five disconnected banks reach below 3 m, the outdoor sand stops
    # above 4 m. Follow their indices up the inclines to the original seams.
    # A height cut would leave a serrated line across the top of each bank.
    bank = {i for i, v in enumerate(vertices) if point(v)[1] < 3}
    previous = 0
    while len(bank) > previous:
        previous = len(bank)
        for face in faces:
            if bank.intersection(face):
                bank.update(face)
    return bank


def section(vertices, faces, selected):
    order = sorted(selected)
    indices = {old: new for new, old in enumerate(order)}
    # Keep packed tangent frames, half-float UVs and vertex colours intact.
    return ([vertices[i] for i in order],
            [tuple(indices[i] for i in f) for f in faces if f[0] in indices])


def properties(props, vertices, faces, source):
    points = list(map(point, vertices))
    low, high = (tuple(map(bound, zip(*points))) for bound in (min, max))
    center = tuple((a+b)*.5 for a, b in zip(low, high, strict=True))
    sphere = dict(center=center, radius=max(dist(center, p) for p in points) + .001)
    counts = dict(source, vertices=len(vertices), indices=len(faces)*3, primitives=len(faces))
    return bcw.dump(dict(props, source=counts, bounding_box=dict(min=low, max=high), bounding_sphere=sphere))


def build_files(packs):
    files = {}
    for port, pack in PORTS.items():
        root = TERRAIN.format(port)
        model = packs / pack / 'files' / root
        settings = bcw.load(model / 'settings')
        surfaces = settings['lod_hierrarchy']['LOD0']['surfaces']
        for name, (stride, count, triangles) in SAND.items():
            path = model / 'render' / name
            vertices, faces = decode((path / MESH).read_bytes(), stride)
            props = bcw.load(path / PROPS)
            bank = underground(vertices, faces)
            if len(bank) != count or sum(f[0] in bank for f in faces) != triangles:
                raise ValueError(f'{path}: unexpected underground sand islands')
            local = 'srp_' + name
            material = sand(port, name)
            surfaces.insert(surfaces.index(name) + 1, local)
            settings['material_settings'][local] = dict(material_name=material)
            for label, selection in ((name, set(range(len(vertices))) - bank), (local, bank)):
                folder = root + f'render/{label}/'
                subset, tris = section(vertices, faces, selection)
                source = props['source'] if label == name else dict(mesh_name=local, texture_name=material)
                files[folder + MESH] = encode(subset, tris)
                files[folder + PROPS] = properties(props, subset, tris, source)
        files[root + 'settings'] = bcw.dump(settings)
    return files


def check_files(packs, files):
    for port, pack in PORTS.items():
        root = TERRAIN.format(port)
        model = packs / pack / 'files' / root
        allowed = {root + 'settings'}
        bounds = bcw.load(model / 'render' / PROPS)['bounding_box']
        settings = bcw.loads(files[root + 'settings'])
        surfaces = settings['lod_hierrarchy']['LOD0']['surfaces']
        for name, (stride, count, triangles) in SAND.items():
            local = 'srp_' + name
            assert surfaces.pop(surfaces.index(name)+1) == local
            assert settings['material_settings'].pop(local) == dict(material_name=sand(port, name))
            path = model / 'render' / name
            original, before = decode((path / MESH).read_bytes(), stride)
            props = bcw.load(path / PROPS)
            remaining = Counter(tuple(original[i] for i in f) for f in before)
            for label in (name, local):
                folder = root + f'render/{label}/'
                allowed.update((folder + MESH, folder + PROPS))
                vertices, faces = decode(files[folder + MESH], stride)
                after = bcw.loads(files[folder + PROPS])
                assert after['type'] == props['type'] and after['version'] == props['version']
                assert set(i for f in faces for i in f) == set(range(len(vertices)))
                remaining.subtract(tuple(vertices[i] for i in f) for f in faces)
                source = after['source']
                assert source['indices'] == 3*len(faces) and source['primitives'] == len(faces)
                assert source['vertices'] == len(vertices)
                if label == local:
                    assert len(vertices) == count and len(faces) == triangles
                    assert source['mesh_name'] == local and source['texture_name'] == sand(port, name)
                else:
                    assert len(vertices) + count == len(original)
                    assert all(point(v)[1] > 4 for v in vertices)
                sphere = after['bounding_sphere']
                for p in map(point, vertices):
                    assert dist(p, sphere['center']) <= sphere['radius']
                    for box in (bounds, after['bounding_box']):
                        assert all(a <= b <= c for a, b, c in zip(box['min'], p, box['max'], strict=True))
            assert not any(remaining.values())  # Every ordered triangle exactly once, including all vertex bytes.
        # All other render surfaces (including the blended ramps), higher
        # LODs, walker/shot data and game material bindings stay native.
        assert settings == bcw.load(model / 'settings')
        assert {k for k in files if k.startswith(root)} == allowed
