"""Per texel of each of the VSS's three textures: the 3D point of the plain body drawn there, its normal,
and its coverage (1 drawn, 2 grown 12 texels outward so mips and bilinear reads stay on painted data).
The suppressor's faces are drawn last and own the texels they share with small faces elsewhere; the
spare magazine beside the gun (bind pose) shares every texel with the one in it and is left out.
Writes <work>/maps.npz."""
import sys
from pathlib import Path
import numpy as np
from PIL import Image
from common import PACK, WORK, MODEL, TEXTURES, plain

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "weapon-icons"))
import renderer as R  # noqa: E402


def raster(part, size):
    H = W = size
    pos = np.zeros((H, W, 3), np.float32); nrm = np.zeros((H, W, 3), np.float32)
    cov = np.zeros((H, W), np.uint8)
    uv = part.uv
    cen = part.position[part.triangles].mean(1)
    can = (cen[:, 2] > 0.318) & (np.hypot(cen[:, 0], cen[:, 1] - 0.048) > 0.010)
    order = np.argsort(can, kind="stable")
    if part.name == "sr3_mag_s":
        order = order[cen[order, 0] > -0.05]   # not the spare beside the gun, on its right
    for a, b, c in part.triangles[order]:          # UVs outside 0..1 wrap: each triangle in its own tile
        tu = uv[[a, b, c]].copy()
        tu -= np.floor(tu.min(0))
        xs, ys = tu[:, 0] * W, tu[:, 1] * H
        x0, x1 = int(np.floor(xs.min())), int(np.ceil(xs.max()))
        y0, y1 = int(np.floor(ys.min())), int(np.ceil(ys.max()))
        d = (ys[1]-ys[2])*(xs[0]-xs[2]) + (xs[2]-xs[1])*(ys[0]-ys[2])
        if abs(d) < 1e-12: continue
        gx, gy = np.meshgrid(np.arange(x0-1, x1+1)+.5, np.arange(y0-1, y1+1)+.5)
        w0 = ((ys[1]-ys[2])*(gx-xs[2]) + (xs[2]-xs[1])*(gy-ys[2]))/d
        w1 = ((ys[2]-ys[0])*(gx-xs[2]) + (xs[0]-xs[2])*(gy-ys[2]))/d
        w2 = 1-w0-w1
        m = (w0 >= 0) & (w1 >= 0) & (w2 >= 0)
        if not m.any(): continue
        P = w0[m,None]*part.position[a] + w1[m,None]*part.position[b] + w2[m,None]*part.position[c]
        N = w0[m,None]*part.normal[a] + w1[m,None]*part.normal[b] + w2[m,None]*part.normal[c]
        X = (gx[m]-.5).astype(int) % W; Y = (gy[m]-.5).astype(int) % H
        pos[Y, X] = P; nrm[Y, X] = N; cov[Y, X] = 1
    n = np.linalg.norm(nrm, axis=2, keepdims=True); nrm /= np.maximum(n, 1e-9)
    return pos, nrm, cov


def dilate(pos, nrm, cov, steps):
    pos, nrm, cov = pos.copy(), nrm.copy(), cov.copy()
    for _ in range(steps):
        empty = cov == 0
        for dy, dx in ((0,1),(0,-1),(1,0),(-1,0)):
            sp = np.roll(pos, (dy,dx), (0,1)); sn = np.roll(nrm, (dy,dx), (0,1)); sc = np.roll(cov, (dy,dx), (0,1))
            take = empty & (sc > 0)
            pos[take] = sp[take]; nrm[take] = sn[take]; cov[take] = 2
            empty &= ~take
    return pos, nrm, cov


parts = {p.name: p for p in R.right_handed(R.rifle_parts(PACK, MODEL))}
out = {}
for name, (_, part) in TEXTURES.items():
    size = Image.open(plain(name)).width
    pos, nrm, cov = dilate(*raster(parts[part], size), 12)
    out[part+"_pos"], out[part+"_nrm"], out[part+"_cov"] = pos, nrm, cov
    print(part, "covered", (cov==1).mean().round(3), "grown", (cov==2).mean().round(3))
np.savez_compressed(WORK / "maps.npz", **out)
