"""Author acoustic zones from placed ceiling and floor collision on maps without retail zones."""
from collections import defaultdict, deque
from math import log

import numpy as np


# CFORM game material IDs shared by Clear Sky and Shadow of Chernobyl.
# A roof can be wood, concrete, metal, glass, tile, bricks, sheet roofing or
# stucco. A tree, wire fence, cloth flap or invisible player limit cannot.
ROOF_MATERIALS = (0, 2, 3, 5, 6, 12, 13, 18, 19, 49, 53, 60)
FLOOR_MATERIALS = (*ROOF_MATERIALS, 4, 7, 8, 10, 15, 16, 93, 94)


def source_geometry(cform, mounted):
    """Match original CFORM face metadata to the triangles actually mounted by 0.26g."""
    data = cform.read_bytes()
    version, vertices, faces = map(int, np.frombuffer(data, '<u4', 3))
    if version != 4 or len(data) != 36 + 12 * vertices + 16 * faces:
        raise ValueError(f'{cform}: unexpected CFORM version or size')
    xyz = np.frombuffer(data, '<f4', vertices * 3, 36).reshape(-1, 3)
    records = np.frombuffer(data, '<u4', faces * 4, 36 + 12 * vertices).reshape(-1, 4)
    source = xyz[records[:, :3]]
    # The converter retains vertex order and coordinates. Quantization absorbs
    # submillimetre float noise when placing the mesh in the game world.
    def keys(triangles):
        return np.ascontiguousarray(np.rint(triangles * 1000).astype('<i4')).reshape(-1, 9).view('V36').ravel()
    present = np.isin(keys(source), keys(mounted))
    if np.count_nonzero(present) < .9 * len(mounted):
        raise ValueError(f'{cform}: collision does not match the mounted layout')
    packed = records[present, 3]
    return source[present], packed & 0x3fff, packed >> 16


def horizontal_hits(triangles, materials, sectors, cell):
    """Sample triangle heights and face directions on a regular horizontal grid."""
    records = []
    for offset in range(0, len(triangles), 512):
        group = triangles[offset:offset+512]
        group_material = materials[offset:offset+512]
        group_sector = sectors[offset:offset+512]
        a, b, c = group.transpose(1, 0, 2)
        u, v = b - a, c - a
        normals = np.cross(u, v)
        selected = np.abs(normals[:, 1]) > 0.57358 * np.linalg.norm(normals, axis=1)
        selected &= np.where(normals[:, 1] < 0, np.isin(group_material, ROOF_MATERIALS),
                             np.isin(group_material, FLOOR_MATERIALS))
        tri = group[selected]
        if not len(tri):
            continue
        lo = np.ceil(tri.min(axis=1)[:, [0, 2]] / cell - .5).astype(int)
        hi = np.floor(tri.max(axis=1)[:, [0, 2]] / cell - .5).astype(int)
        width, depth = (hi - lo + 1).clip(min=0).T
        size = width * depth
        index = np.repeat(np.arange(len(tri)), size)
        if not len(index):
            continue
        at = np.arange(len(index)) - np.repeat(size.cumsum() - size, size)
        x = lo[index, 0] + at % width[index]
        z = lo[index, 1] + at // width[index]
        a, u, v = a[selected][index], u[selected][index], v[selected][index]
        normal = normals[selected, 1][index]
        dx, dz = (x + .5) * cell - a[:, 0], (z + .5) * cell - a[:, 2]
        s = (dx * v[:, 2] - dz * v[:, 0]) / -normal
        t = (u[:, 0] * dz - u[:, 2] * dx) / -normal
        inside = (s >= 0) & (t >= 0) & (s + t <= 1)
        height = a[:, 1] + s * u[:, 1] + t * v[:, 1]
        records.extend(zip(x[inside].tolist(), z[inside].tolist(), height[inside].tolist(),
                           (normal[inside] < 0).tolist(), group_sector[selected][index[inside]].tolist()))
    return records


def rooms_under_cover(triangles, materials, sectors, cell):
    """Air between an upward floor and the next solid, downward ceiling."""
    columns = defaultdict(dict)
    for x, z, y, ceiling, sector in horizontal_hits(triangles, materials, sectors, cell):
        surfaces = columns[x, z]
        height = round(y, 2)
        faces, old_sector = surfaces.get(height, (0, sector))
        surfaces[height] = (faces | (2 if ceiling else 1), sector if ceiling else old_sector)
    interiors = defaultdict(list)
    for key, surfaces in columns.items():
        ordered = sorted(surfaces.items())
        for (floor, (below, _)), (roof, (above, sector)) in zip(ordered, ordered[1:]):
            if below & 1 and above & 2 and roof - floor >= 1.8:
                interiors[key].append((floor, roof, sector))
    return interiors


def components(interiors):
    """Group adjacent samples of a storey, keeping stacked spaces separate."""
    remaining = {(x, z, *span) for (x, z), spans in interiors.items() for span in spans}
    for seed in sorted(remaining):
        if seed not in remaining:
            continue
        remaining.remove(seed)
        region, queue = [], deque([seed])
        while queue:
            x, z, floor, roof, sector = queue.popleft()
            region.append((x, z, floor, roof))
            for nx, nz in ((x+1, z), (x-1, z), (x, z+1), (x, z-1)):
                for low, high, adjacent in interiors.get((nx, nz), ()):
                    other = (nx, nz, low, high, adjacent)
                    if sector == adjacent and other in remaining and abs(low-floor) <= .6 and abs(high-roof) <= .6:
                        remaining.remove(other)
                        queue.append(other)
        yield region


def rectangles(points):
    """Partition a footprint without bridging holes or filling an open courtyard."""
    rows = defaultdict(list)
    for x, z in points:
        rows[z].append(x)
    active = {}
    out = []
    for z, xs in sorted(rows.items()):
        spans = []
        for x in sorted(xs):
            if spans and x == spans[-1][1]:
                spans[-1] = (spans[-1][0], x + 1)
            else:
                spans.append((x, x+1))
        next_row = {}
        for span in spans:
            if span in active and active[span][1] == z:
                first, _ = active.pop(span)
            else:
                first = z
            next_row[span] = (first, z+1)
        out.extend((*span, *depth) for span, depth in active.items())
        active = next_row
    return out + [(*span, *depth) for span, depth in active.items()]


def donor_rooms(catalog):
    # Fit the physical proportions of an indoor volume to a box actually used
    # by retail. The result names a retail mix and keeps its cross-room setting.
    candidates = []
    for level in catalog:
        for env in level['environments'].values():
            if 'outdoor' in env['room']:
                continue
            for mesh in env['meshes'].values():
                if mesh['kind'] == 1:
                    width, length = sorted((2*mesh['hx'], 2*mesh['hz']))
                    candidates.append(((width, length, 2*mesh['hy']), {k: v for k, v in env.items() if k != 'meshes'}))
    return candidates


def box(x0, x1, z0, z1, floor, roof, geometry):
    return {'kind': 1, 'geometry': geometry, 'x': (x0+x1)/2, 'y': round((floor+roof)/2, 4),
            'z': (z0+z1)/2, 'hx': (x1-x0)/2, 'hy': round((roof-floor)/2, 4), 'hz': (z1-z0)/2,
            **{f'r{i}{j}': float(i == j) for i in range(3) for j in range(3)}}


def imported_layout(path, cform, catalog, cell=2):
    triangles = np.fromfile(path, dtype='<f4').reshape(-1, 3, 3)
    interiors = rooms_under_cover(*source_geometry(cform, triangles), cell)
    candidates = donor_rooms(catalog)
    top = float(np.ceil(triangles[:, :, 1].max())) + 1
    # The outdoor plane sits above every ceiling. Its lower face is the
    # surface seen from open ground by the same upward ray as on retail maps.
    x0, _, z0 = np.floor(triangles.min(axis=(0, 1))).tolist()
    x1, _, z1 = np.ceil(triangles.max(axis=(0, 1))).tolist()
    outdoors = next(env for level in catalog for env in level['environments'].values()
                    if env['room'] == 'rudnya_outdoor' and env.get('ambient_sound'))
    envs = {'outdoors': {**outdoors, 'meshes': {'m0': box(x0, x1, z0, z1, top, top+1, 0)}}}
    profiles = {}
    rooms = 0
    for region in components(interiors):
        if len(region) < 2:
            continue  # a single cell cannot distinguish a roof from a prop
        points = {(x, z): (floor, roof) for x, z, floor, roof in region}
        xs, zs, floors, roofs = np.asarray(region).T
        dims = (*sorted(((np.ptp(xs)+1)*cell, (np.ptp(zs)+1)*cell)), np.median(roofs-floors))
        def distance(candidate):
            return sum(log(a/b)**2 for a, b in zip(dims, candidate[0]))
        _, profile = min(candidates, key=distance)
        # Retail reuses echo names across maps with different ambience or mono settings.
        signature = tuple(sorted(profile.items()))
        key = profiles.setdefault(signature, f"room_{len(profiles):02d}")
        env = envs.setdefault(key, {**profile, 'meshes': {}})
        # Each rectangle covers occupied cells within this sector and storey.
        # Use the median floor and ceiling of its own sampled footprint.
        for left, right, near, far in rectangles(points):
            covered = [points[x,z] for x in range(left, right) for z in range(near, far)]
            floor, roof = np.median(covered, axis=0).round(3).tolist()
            env['meshes'][f'm{len(env["meshes"]):04d}'] = box(left*cell, right*cell, near*cell, far*cell,
                                                              floor, roof, rooms)
        rooms += 1
    if not rooms:
        raise ValueError(f'{path}: no physical interiors')
    return {'version': 1, 'environments': envs}, rooms
