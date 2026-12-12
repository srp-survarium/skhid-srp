"""Project the original mesh into the river panorama. The axes run along, down and across it."""

import numpy as np
from scipy import ndimage, sparse


def points(part):
    return part.position[:, [2, 1, 0]] * [1000, -1000, 1000] + [285, 90, 0]


def pieces(pos, tri):
    _, index = np.unique(np.round(pos, 3), axis=0, return_inverse=True)
    v = index[tri]
    graph = sparse.coo_matrix(
        (np.ones(v.size), (v.ravel(), np.roll(v, 1, 1).ravel())), shape=(index.max() + 1,) * 2
    )
    _, group = sparse.csgraph.connected_components(graph, directed=False)
    labels = group[index]
    return np.argsort(np.argsort(-np.bincount(labels), kind="stable"))[labels]


def project(part, work):
    """Map each texel to the outermost face, extending edge samples through the mip gutter."""
    pos = points(part)
    geom = np.c_[pos, part.normal[:, [2, 1, 0]] * [1, -1, 1]]
    comp = pieces(pos, part.triangles)
    size = len(part.diffuse)
    assert part.diffuse.shape in ((1024, 1024, 4), (2048, 2048, 4))
    grid = np.zeros((size, size, 9), "<f4")
    grid[:, :, 6] = -1
    for face in sorted(part.triangles, key=lambda f: abs(pos[f, 2].mean())):
        uv = part.uv[face] * size
        a, b, c = uv
        basis = np.array([a - c, b - c]).T
        if abs(np.linalg.det(basis)) < 1e-8:
            continue
        i, j = np.floor(uv.min(0)).astype(int)
        k, l = np.ceil(uv.max(0)).astype(int)
        y, x = np.mgrid[j:l, i:k].reshape(2, -1)
        u, v = np.linalg.solve(basis, np.stack([x, y]) + 0.5 - c[:, None])
        keep = (u >= 0) & (v >= 0) & (u + v <= 1)
        y, x = y[keep] % size, x[keep] % size
        data = np.stack([u, v, 1 - u - v], 1)[keep] @ geom[face]
        old = grid[y, x]
        grid[y, x, :6] = data
        grid[y, x, 6] = comp[face[0]]
        grid[y, x, 7] = np.maximum(
            old[:, 7], (old[:, 6] >= 0) & (np.linalg.norm(old[:, :3] - data[:, :3], axis=1) > 1.0)
        )
    gaps = grid[:, :, 6] < 0
    d, ix = ndimage.distance_transform_edt(gaps, return_indices=True)
    grid = grid[tuple(ix)]
    grid[:, :, 8] = d
    grid.tofile(work / "surface.f32")
    np.concatenate(
        [part.diffuse[:, :, :3], part.roughness[:, :, :3], part.fresnel[:, :, :3]], axis=2
    ).tofile(work / "native.rgb")
