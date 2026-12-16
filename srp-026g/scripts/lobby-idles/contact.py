"""Fit the gloved finger pad to the visible side of each lobby model."""
import struct

import numpy as np


def surface(folder, rotation):
    """LOD0 triangles in the offset bone's frame. Leave out independently
    animated surfaces (e.g. the loose shell parked at the bind-pose origin)."""
    data = (folder / 'render/bind_pose').read_bytes()
    at = 2
    for _ in range(struct.unpack_from('<H', data)[0]):
        end = data.index(0, at)
        if data[at:end] == b'offset':
            pose = struct.unpack_from('<9f', data, end + 1)
            break
        at = end + 37
    else:
        raise ValueError(f'{folder}: no offset bone')
    basis = rotation(pose[3:6])
    triangles = []
    for path in sorted(folder.glob('render/*/converted_model')):
        raw = path.read_bytes()
        kind, size, count = struct.unpack_from('<III', raw)
        stride = (size - 4) // count
        if kind != 3 or stride not in (36, 40, 44, 48):
            raise ValueError(f'{path}: expected skinned vertices')
        weights = (stride - 36) // 4 + 1
        ids = np.ndarray((count, weights), 'u1', raw, 24, (stride, 1))
        points = np.ndarray((count, 3), '<f4', raw, 12, (stride, 4))
        kind, _, indices = struct.unpack_from('<III', raw, 8 + size)
        if kind != 4 or indices % 3:
            raise ValueError(f'{path}: expected triangles')
        faces = np.frombuffer(raw, '<u2', indices, 20 + size).reshape(-1, 3)
        points = (points - pose[:3]) @ basis.T
        # Some disconnected animated props are bound off to the side.
        # Exclude bones entirely beyond the outside of the hand.
        mask = np.ones(count, dtype=bool)
        for bone in np.unique(ids[:, 0]):
            if bone > 1:
                own = ids[:, 0] == bone
                if points[own, 0].max() < -.045 or path.parent.name == 'ammo_12cal_s':
                    mask[own] = False
        triangles.append(points[faces[mask[faces].all(axis=1)]])
    return np.concatenate(triangles)


def glove(folder, rotation, names):
    """Skin the reference glove's index vertices by their original weights."""
    data = (folder / 'render/bind_pose').read_bytes()
    at = 2
    bones = {}
    for i in range(struct.unpack_from('<H', data)[0]):
        end = data.index(0, at)
        pose = struct.unpack_from('<9f', data, end + 1)
        bones[data[at:end].decode()] = i, pose
        at = end + 37
    raw = next(folder.glob('render/*/converted_model')).read_bytes()
    _, size, count = struct.unpack_from('<III', raw)
    stride = (size - 4) // count
    influences = (stride - 36) // 4 + 1
    points = np.ndarray((count, 3), '<f4', raw, 12, (stride, 4))
    ids = np.ndarray((count, influences), 'u1', raw, 24, (stride, 1))
    w = np.ndarray((count, influences - 1), '<f4', raw, 28, (stride, 4))
    weights = np.column_stack((w, 1 - w.sum(axis=1)))
    local = []
    for name in names:
        i, pose = bones[name]
        amount = np.where(ids == i, weights, 0).sum(axis=1)
        local.append(np.column_stack(((points - pose[:3]) @ rotation(pose[3:6]).T,
                                      np.ones(count))) * amount[:, None])
    # Exclude vertices shared with the palm and the base of the finger.
    keep = (sum(x[:, 3] for x in local) > .999) & ((local[1][:, 3] + local[2][:, 3]) > .4)
    return [x[keep] for x in local]


def skin(glove, joints):
    return sum(v[:, :3] @ r + v[:, 3:] * p for v, (p, r) in zip(glove, joints))


def gap(mesh, points):
    """Signed gap from each glove vertex to the model's near side.
    Interpolate the mesh's X coordinate at the vertex's Y,Z."""
    low, high = points.min(axis=0), points.max(axis=0)
    near = mesh[(mesh.min(axis=1) < high + .02).all(axis=1)
                & (mesh.max(axis=1) > low - .02).all(axis=1)]
    a, b, c = near.transpose(1, 0, 2)
    u, v = b - a, c - a
    area = np.cross(u, v)[:, 0]
    valid = abs(area) > 1e-10
    a, u, v, area = a[valid], u[valid], v[valid], area[valid]
    x, y, z = (points[:, None] - a).transpose(2, 0, 1)
    s = (y * v[:, 2] - z * v[:, 1]) / area
    t = (z * u[:, 1] - y * u[:, 2]) / area
    dx = s * u[:, 0] + t * v[:, 0] - x
    return np.min(dx, where=(s >= 0) & (t >= 0) & (s + t <= 1), initial=np.inf)


def fit(mesh, glove, pose):
    centre = skin(glove, pose(0, 0))
    near = mesh[(mesh.min(axis=1) < centre.max(axis=0) + .05).all(axis=1)
                & (mesh.max(axis=1) > centre.min(axis=0) - .05).all(axis=1)]
    # Bend the three joints together. Allow a millimetre of compression
    # at the pad so a slightly thinner glove still makes contact. If the
    # finger curls past the edge, try again slightly higher on the side.
    fits = []
    for lift in (.08, .14, .20, .26, 0, -.06, .32):
        lo, hi = -.26, .24
        for _ in range(10):
            mid = (lo + hi) / 2
            if gap(near, skin(glove, pose(lift, mid))) > -.001:
                lo = mid
            else:
                hi = mid
        joints = pose(lift, lo)
        end, r = joints[-1]
        tip = end - .024 * r[0]
        error = abs(gap(near, skin(glove, joints)) + .001)
        if error < .00025 and tip[0] < -.009:
            if tip[0] < -.016:
                return joints
            # Narrow pistol models have less room. Prefer the least curl.
            fits.append((tip[0] + error, joints))
    if not fits:
        raise ValueError('could not fit the index pad to the model')
    return min(fits, key=lambda fit: fit[0])[1]
