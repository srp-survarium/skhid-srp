"""Project hand-painted artwork onto decal meshes and write block-preserving DDS maps."""

import io
import struct

import numpy as np
from PIL import Image
from scipy import ndimage as ndi, sparse


def pieces(pos, tri):
    _, index = np.unique(np.round(pos, 3), axis=0, return_inverse=True)
    v = index[tri]
    graph = sparse.coo_matrix(
        (np.ones(v.size), (v.ravel(), np.roll(v, 1, 1).ravel())), shape=(index.max() + 1,) * 2
    )
    _, group = sparse.csgraph.connected_components(graph, directed=False)
    labels = group[index]
    return np.argsort(np.argsort(-np.bincount(labels), kind="stable"))[labels]


def project(pos, normals, triangles, uv_coords, size):
    """Return artwork coordinates, normals, component rank and distance to the nearest UV island."""
    geom = np.c_[pos, normals]
    comp = pieces(pos, triangles)
    grid = np.zeros((size, size, 8), "<f4")
    grid[:, :, 6] = -1
    for face in sorted(triangles, key=lambda f: abs(pos[f, 2].mean())):
        a, b, c = uv = uv_coords[face] * size
        basis = np.array([a - c, b - c]).T
        if abs(np.linalg.det(basis)) < 1e-8:
            continue
        i, j = np.floor(uv.min(0)).astype(int)
        k, bottom = np.ceil(uv.max(0)).astype(int)
        y, x = np.mgrid[j:bottom, i:k].reshape(2, -1)
        u, v = np.linalg.solve(basis, np.stack([x, y]) + 0.5 - c[:, None])
        keep = (u >= 0) & (v >= 0) & (u + v <= 1)
        y, x = y[keep] % size, x[keep] % size
        data = np.stack([u, v, 1 - u - v], 1)[keep] @ geom[face]
        grid[y, x, :6] = data
        grid[y, x, 6] = comp[face[0]]
    gaps = grid[:, :, 6] < 0
    d, ix = ndi.distance_transform_edt(gaps, return_indices=True)
    grid = grid[tuple(ix)]
    grid[:, :, 7] = d
    return grid


def unit(x):
    return np.clip(x, 0, 1)


def mix(a, b, x):
    return a + (b - a) * x[..., None]


def write_dds(source, target, values):
    """Keep the original header, trailing flag and unmodified blocks at every mip level."""
    data = bytearray(source.read_bytes())
    fourcc = data[84:88].decode()
    bs = {"DXT1": 8, "DXT5": 16}[fourcc]
    mode = "RGB" if bs == 8 else "RGBA"
    old = Image.open(io.BytesIO(data)).convert(mode)
    new = Image.fromarray(np.rint(values).clip(0, 255).astype("uint8"))
    assert new.mode == mode and old.size == new.size
    offset = 128
    for _ in range(struct.unpack_from("<I", data, 28)[0]):
        encoded = io.BytesIO()
        new.save(encoded, format="DDS", pixel_format=fourcc)
        blocks = np.frombuffer(encoded.getvalue(), np.uint8, offset=128).reshape(-1, bs)
        keep = (
            np.all(np.asarray(new) == np.asarray(old), axis=2)
            .reshape(new.height // 4, 4, new.width // 4, 4)
            .all((1, 3))
            .ravel()
        )
        original = np.frombuffer(data, np.uint8, count=blocks.size, offset=offset).reshape(-1, bs)
        original[~keep] = blocks[~keep]
        offset += blocks.size
        size = (new.width // 2, new.height // 2)
        new = new.resize(size, Image.Resampling.LANCZOS)
        old = old.resize(size, Image.Resampling.LANCZOS)
    assert offset == len(data) - 1, (offset, len(data))
    target.write_bytes(data)
    print(target.name, flush=True)
