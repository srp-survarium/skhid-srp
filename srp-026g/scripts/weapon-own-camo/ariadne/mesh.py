"""Reproject a single frieze onto the mounted model's UVs, including wrap onto the spine."""

from pathlib import Path
import os
import sys
import numpy as np
from scipy import ndimage as ndi

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parents[1] / "weapon-icons"))
import renderer

WORK = Path(os.environ["ARIADNE_WORK"])
OUT = WORK
BASE = WORK / "base"
MODEL = Path("models/weapons/remodel_069/ash_12/ash_12.skinned_model")
MAPS = Path("textures/weapons/assault/ash_12")
DESIGN = (1600, 680)
SUFFIXES = ["", "_smap", "_fmap", "_nmap"]


def samples(p, triangles, size):
    for tri in triangles:
        a, b, c = p.uv[tri] * size
        mat = np.array([a - c, b - c]).T
        if abs(np.linalg.det(mat)) < 1e-8:
            continue
        x0, y0 = np.floor(np.minimum.reduce([a, b, c])).astype(int)
        x1, y1 = np.ceil(np.maximum.reduce([a, b, c])).astype(int)
        iy, ix = np.mgrid[y0:y1, x0:x1]
        f, g = np.linalg.inv(mat) @ (np.vstack([ix.ravel(), iy.ravel()]) + 0.5 - c[:, None])
        mask = (f >= 0) & (g >= 0) & (f + g <= 1)
        if not mask.any():
            continue
        i, j = iy.ravel()[mask], ix.ravel()[mask]
        f, g = f[mask], g[mask]
        yield tri, i, j, f, g


def raster():
    parts = renderer.right_handed(renderer.rifle_parts(BASE, MODEL))
    p = parts[0]
    points = np.concatenate([q.position[np.unique(q.triangles)] for q in parts])
    mid = (points.max(0) + points.min(0)) / 2
    scale = min(0.94 * np.array(DESIGN) / np.ptp(points, axis=0)[[2, 1]])
    coords = (p.position - mid) * [scale, -scale, scale] + [mid[0] * scale, 340, 800]
    size = len(p.diffuse)
    surface = np.zeros((size, size, 6), np.float32)
    hits = np.zeros((size, size), np.uint8)
    data = np.hstack((coords, p.normal))
    triangles = p.triangles
    for tri, i, j, f, g in samples(
        p, triangles[np.argsort(abs(p.normal[triangles, 0].mean(1)), kind="stable")], size
    ):
        old = surface[i, j]
        texel = np.stack([f, g, 1.0 - f - g], 1) @ data[tri]
        hits[i, j] |= np.where(texel[:, 0] > 0, 2, 1).astype("uint8")
        hits[i, j] |= 4 * ((abs(texel[:, 2] - old[:, 2]) > 4) & (old[:, 2] > 0)).astype("uint8")
        surface[i, j] = texel
    stop = np.zeros(hits.shape, bool)
    other = parts[1]
    for _, i, j, _, _ in samples(other, other.triangles, size):
        stop[i, j] = True
    np.save(WORK / "isolate.npy", ndi.maximum_filter(stop, size=11))
    for name, mask in [("all", hits != 0), ("top", surface[:, :, 1] < 200), ("mag", surface[:, :, 1] > 370)]:
        print(name, np.bincount(hits[mask]))
    # Extend the closest island into the gutters. Use original map data outside the design.
    dist, ix = ndi.distance_transform_edt(hits == 0, return_indices=True)
    np.save(WORK / "atlas.npy", np.dstack((surface[tuple(ix)], dist.astype("f"), hits)))
    print("Design units per model unit", scale, "origin", mid)


if __name__ == "__main__":
    raster()
