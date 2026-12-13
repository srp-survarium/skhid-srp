"""Painting helpers: seamless noise by 3D position, masked blurs, colour."""
import numpy as np
from scipy import ndimage as ndi

def _hash(ix, iy, iz, seed):
    h = (ix.astype(np.uint32) * np.uint32(374761393) + iy.astype(np.uint32) * np.uint32(668265263)
         + iz.astype(np.uint32) * np.uint32(2147483647) + np.uint32((seed * 1274126177) & 0xFFFFFFFF))
    h = (h ^ (h >> np.uint32(13))) * np.uint32(1274126177)
    h = h ^ (h >> np.uint32(16))
    return (h & np.uint32(0xFFFFFF)).astype(np.float32) / np.float32(0xFFFFFF)

def vnoise(p, freq, seed=0):
    """Value noise in 0..1 at points p (N,3) metres; freq = cells per metre (scalar or 3)."""
    q = p * np.asarray(freq, np.float32)
    i = np.floor(q).astype(np.int64); f = (q - i).astype(np.float32); f = f * f * (3 - 2 * f)
    out = np.zeros(len(p), np.float32)
    for dx in (0, 1):
        for dy in (0, 1):
            for dz in (0, 1):
                w = (f[:, 0] if dx else 1 - f[:, 0]) * (f[:, 1] if dy else 1 - f[:, 1]) * (f[:, 2] if dz else 1 - f[:, 2])
                out += w * _hash(i[:, 0] + dx, i[:, 1] + dy, i[:, 2] + dz, seed)
    return out

def fbm(p, freq, octaves=4, seed=0, gain=0.5, lac=2.0):
    out = np.zeros(len(p), np.float32); amp = 1.0; tot = 0.0; fr = np.asarray(freq, np.float32)
    for o in range(octaves):
        out += amp * vnoise(p, fr, seed + 17 * o); tot += amp; amp *= gain; fr = fr * lac
    return out / tot

def smooth(x, a, b):
    t = np.clip((x - a) / (b - a), 0, 1); return t * t * (3 - 2 * t)

def mblur(img, mask, sigma):
    """Gaussian blur that ignores texels outside mask (normalised convolution)."""
    m = mask.astype(np.float32)
    if img.ndim == 3:
        num = np.dstack([ndi.gaussian_filter(img[..., c] * m, sigma) for c in range(img.shape[2])])
        return num / np.maximum(ndi.gaussian_filter(m, sigma), 1e-4)[..., None]
    return ndi.gaussian_filter(img * m, sigma) / np.maximum(ndi.gaussian_filter(m, sigma), 1e-4)

def rgb(r, g, b): return np.array([r, g, b], np.float32) / 255.0
def mix(a, b, t):
    """a, b: colours (..., 3) or fields; t: field. A field against colours gains a last axis."""
    a, b, t = np.asarray(a, np.float32), np.asarray(b, np.float32), np.asarray(t, np.float32)
    colour = (a.ndim and a.shape[-1] == 3) or (b.ndim and b.shape[-1] == 3)
    if colour and t.ndim and not (t.shape[-1] == 3 and t.ndim == max(a.ndim, b.ndim)): t = t[..., None]
    return a * (1 - t) + b * t
