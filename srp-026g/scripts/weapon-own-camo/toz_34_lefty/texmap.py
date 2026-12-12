"""Per texel of the TOZ-34 body's texture: the 3D point drawn there, its normal, the stored tangent
frame, the true derivatives of position by texel (for normal maps from heights), the UV island.
Mirrored islands (receiver and barrel sides share texels) keep the weapon's right side's point
(-x in the right-handed frame), as do texels two parts share."""
import numpy as np
from common import *

part = body(); isl = islands(part); W = H = SIZE
pos = np.zeros((H, W, 3), np.float32); nrm = np.zeros((H, W, 3), np.float32)
tan = np.zeros((H, W, 3), np.float32); bit = np.zeros((H, W, 3), np.float32)
pu = np.zeros((H, W, 3), np.float32); pv = np.zeros((H, W, 3), np.float32)
ident = np.full((H, W), -1, np.int16)
cen = part.position[part.triangles].mean(1)
order = np.argsort(-cen[:, 0], kind="stable")         # +x first, -x (the right side) last: it wins
for t in order:
    a, b, c = part.triangles[t]
    tu = part.uv[[a, b, c]].copy(); tu -= np.floor(tu.min(0))
    xs, ys = tu[:, 0] * W, tu[:, 1] * H
    d = (ys[1]-ys[2])*(xs[0]-xs[2]) + (xs[2]-xs[1])*(ys[0]-ys[2])
    if abs(d) < 1e-12: continue
    x0, x1 = int(np.floor(xs.min())), int(np.ceil(xs.max())); y0, y1 = int(np.floor(ys.min())), int(np.ceil(ys.max()))
    gx, gy = np.meshgrid(np.arange(x0-1, x1+2)+.5, np.arange(y0-1, y1+2)+.5)
    w0 = ((ys[1]-ys[2])*(gx-xs[2]) + (xs[2]-xs[1])*(gy-ys[2]))/d
    w1 = ((ys[2]-ys[0])*(gx-xs[2]) + (xs[0]-xs[2])*(gy-ys[2]))/d
    w2 = 1-w0-w1
    e = -0.75/np.sqrt(abs(d))*0   # exact; dilation below
    m = (w0 >= e) & (w1 >= e) & (w2 >= e)
    if not m.any(): continue
    P = part.position[[a, b, c]]
    # dP/d(texel x), dP/d(texel y): solve from the triangle's edges
    E = np.array([[xs[1]-xs[0], ys[1]-ys[0]], [xs[2]-xs[0], ys[2]-ys[0]]])
    D = np.linalg.solve(E, np.array([P[1]-P[0], P[2]-P[0]]))
    X = (gx[m]-.5).astype(int) % W; Y = (gy[m]-.5).astype(int) % H
    wt = np.stack([w0[m], w1[m], w2[m]], 1)
    pos[Y, X] = wt @ P; nrm[Y, X] = wt @ part.normal[[a, b, c]]
    tan[Y, X] = wt @ part.tangent[[a, b, c]]; bit[Y, X] = wt @ part.bitangent[[a, b, c]]
    pu[Y, X] = D[0]; pv[Y, X] = D[1]; ident[Y, X] = isl[t]
cov = ident >= 0
# dilate 12 texels so mips and bilinear reads stay inside painted data
from scipy import ndimage as ndi
dist, (iy, ix) = ndi.distance_transform_edt(~cov, return_indices=True)
grow = (~cov) & (dist <= 12)
for arr in (pos, nrm, tan, bit, pu, pv, ident):
    arr[grow] = arr[iy[grow], ix[grow]]
for arr in (nrm, tan, bit):
    arr /= np.maximum(np.linalg.norm(arr, axis=2, keepdims=True), 1e-9)
np.savez_compressed(WORK / "maps.npz", pos=pos, nrm=nrm, tan=tan, bit=bit, pu=pu, pv=pv, ident=ident, cov=cov, grown=grow)
print("covered", cov.mean().round(3), "grown", grow.mean().round(3))
