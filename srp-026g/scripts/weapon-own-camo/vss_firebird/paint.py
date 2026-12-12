"""The paint's maps, painted in the gun's own 3D space (texmap.py's maps.npz) so they run on across UV
seams: the painting of flow.py laid over the whole gun, the big surfaces painted whole (their top and
bottom faces carry it on), as inlay where it is gold and enamel elsewhere, then scratched, chipped
through to the steel where the plain gun is worn, dusty in its crevices. The suppressor takes the can
canvas, unrolled round the barrel's axis; everything else the side canvas. Writes
<work>/out/<texture>{,_smap,_fmap,_glow}.png for each plain texture (common.TEXTURES): colour, gloss,
F0 and emission."""
import numpy as np
from PIL import Image, ImageFilter
from common import WORK, TEXTURES, PX, SIDE, CAN, plain

D = np.load(WORK / "maps.npz")
STORY = WORK / "story"
OUT = WORK / "out"


def hexc(h):
    return np.array([int(h[i:i + 2], 16) for i in (1, 3, 5)], np.float32) / 255


def smooth(e0, e1, x):
    t = np.clip((x - e0) / (e1 - e0), 0, 1)
    return t * t * (3 - 2 * t)


# ---------------------------------------------------------------- palette (sRGB) and finishes (gloss, F0)
SMOKE = hexc("#18181b"); SMOKE2 = hexc("#202024"); STEEL = hexc("#7d7e83"); DUST = hexc("#57514a")
BOLE = hexc("#5e0f0b") * 0.9 + 0.1 * hexc("#7c4f14")   # the red under rubbed inlay (water-gilding)
SATIN = (0.34, 0.045); CLEAR = (0.58, 0.05); LINE = (0.36, 0.14); BARE = (0.36, 0.20)
LACQUER = (0.50, 0.045); PAINT = (0.32, 0.045); INLAY = (0.44, 0.24)


# ---------------------------------------------------------------- 3D value noise; mirror() makes it the same on both sides
def _hash(ix, iy, iz):
    h = (ix * 73856093) ^ (iy * 19349663) ^ (iz * 83492791)
    h = (h ^ (h >> 13)) * 1274126177
    return ((h ^ (h >> 16)) & 0xFFFF).astype(np.float32) / 65535.0


def vnoise(p, freq):
    q = p * freq
    i = np.floor(q).astype(np.int64); f = q - i; f = f * f * (3 - 2 * f)
    out = 0.0
    for dx in (0, 1):
        for dy in (0, 1):
            for dz in (0, 1):
                w = (f[:, 0] if dx else 1 - f[:, 0]) * (f[:, 1] if dy else 1 - f[:, 1]) * (f[:, 2] if dz else 1 - f[:, 2])
                out = out + w * _hash(i[:, 0] + dx, i[:, 1] + dy, i[:, 2] + dz)
    return out


def fbm(p, freq, octaves=4):
    s, a, norm = 0.0, 1.0, 0.0
    for o in range(octaves):
        s = s + a * vnoise(p + o * 17.31, freq * 2 ** o); norm += a; a *= 0.5
    return s / norm


def mirror(P):
    return np.c_[np.abs(P[:, 0]), P[:, 1], P[:, 2]]


# ---------------------------------------------------------------- the texels of one texture
class Canvas:
    """Colour, gloss and F0 of a texture's live texels, and how much of each is inlay (it rubs first)."""
    def __init__(self, n, base, finish):
        self.rgb = np.tile(base, (n, 1)).astype(np.float32)
        self.gloss = np.full(n, finish[0], np.float32); self.f0 = np.full(n, finish[1], np.float32)
        self.leaf = np.zeros(n, np.float32)

    def paint(self, idx, alpha, rgb, finish, leaf=0.0):
        a = np.clip(alpha, 0, 1)
        if np.ndim(rgb) == 1: rgb = np.broadcast_to(rgb, (len(a), 3))
        self.rgb[idx] = self.rgb[idx] * (1 - a[:, None]) + rgb * a[:, None]
        self.gloss[idx] = self.gloss[idx] * (1 - a) + finish[0] * a
        self.f0[idx] = self.f0[idx] * (1 - a) + finish[1] * a
        self.leaf[idx] = self.leaf[idx] * (1 - a) + leaf * a


def prep(name):
    """A texture's live texels: their 3D points and normals, the plain diffuse there, and what it says
    of the surface (hp: edge wear and scuffs the artist painted; detail: cavities, seams, scratches)."""
    part = TEXTURES[name][1]
    cov = D[part + "_cov"].reshape(-1); P = D[part + "_pos"].reshape(-1, 3); N = D[part + "_nrm"].reshape(-1, 3)
    live = np.nonzero(cov > 0)[0]
    img = Image.open(plain(name)).convert("RGB"); size = img.width
    orig = np.asarray(img).astype(np.float32) / 255
    lum = orig @ [0.299, 0.587, 0.114]
    L = Image.fromarray((lum * 255).astype(np.uint8))
    b4 = np.asarray(L.filter(ImageFilter.GaussianBlur(4 * size / 2048))).astype(np.float32) / 255
    b1 = np.asarray(L.filter(ImageFilter.GaussianBlur(2.0 * size / 2048))).astype(np.float32) / 255
    b24 = np.asarray(L.filter(ImageFilter.GaussianBlur(24 * size / 2048))).astype(np.float32) / 255
    hp = (b1 - b4).reshape(-1)
    detail = ((b1 + 0.03) / (b24 + 0.03)).reshape(-1)
    soft = np.asarray(img.filter(ImageFilter.GaussianBlur(3 * size / 2048))).astype(np.float32).reshape(-1, 3) / 255
    return dict(live=live, P=P[live], N=N[live], orig=orig.reshape(-1, 3)[live], soft=soft[live], hp=hp[live],
                detail=detail[live], shape=orig.shape)


def write(name, t, cv, emit):
    H, W, _ = t["shape"]
    OUT.mkdir(exist_ok=True)
    for suffix, arr, ground in (("", cv.rgb, 0.06), ("_smap", np.repeat(cv.gloss[:, None], 3, 1), 0),
                                ("_fmap", np.repeat(cv.f0[:, None], 3, 1), 0), ("_glow", emit, 0)):
        full = np.zeros((H * W, 3), np.float32)
        full[:] = ground
        full[t["live"]] = arr
        Image.fromarray((np.clip(full, 0, 1) * 255 + 0.5).astype(np.uint8).reshape(H, W, 3)).save(OUT / f"{name}{suffix}.png")


# ---------------------------------------------------------------- wear
def finish_wear(cv, t, under_rgb, under_fin, detail_power, chip_level):
    """Chips through the paint where the plain gun is worn; the inlay rubs through to its bole first."""
    Pm = mirror(t["P"])
    n = fbm(Pm, 1 / 0.006, 4)
    grit = vnoise(Pm, 1 / 0.0009)
    score = np.clip(t["hp"] * 9, 0, 1.2) * 0.85 + (n - 0.5) * 0.9 + (grit - 0.5) * 0.08
    chip = smooth(chip_level, chip_level + 0.06, score)
    rub = smooth(chip_level - 0.22, chip_level - 0.05, score) * cv.leaf
    cv.paint(np.arange(len(score)), rub * 0.85, BOLE, LACQUER)
    cv.paint(np.arange(len(score)), chip, under_rgb, under_fin)
    det = np.clip(t["detail"], 0.45, 1.6) ** np.asarray(detail_power, np.float32)   # the gun's own cavities
    cv.rgb *= det[:, None]
    cv.gloss *= np.clip(0.75 + 0.25 * det, 0.5, 1.05)


def scratches(cv, idx, q, seed, count, box, colour, finish, length=(0.003, 0.016), angle=0.0, spread=0.35,
              width=0.00010, alpha=(0.25, 0.7), weight=None):
    """Fine scratches over the texels idx at 2D places q: short straight segments in box, mostly along
    `angle`, thinning at both ends."""
    rng = np.random.default_rng(seed)
    order = np.argsort(q[:, 0]); qs = q[order, 0]
    for _ in range(count):
        c = rng.uniform(box[0], box[1]); ln = rng.uniform(*length)
        a = angle + rng.normal(0, spread); dvec = np.array([np.cos(a), np.sin(a)]) * ln / 2
        p0, p1 = c - dvec, c + dvec
        lo, hi = np.searchsorted(qs, [min(p0[0], p1[0]) - 0.001, max(p0[0], p1[0]) + 0.001])
        sel = order[lo:hi]
        if not len(sel): continue
        Q = q[sel]
        near = (Q[:, 1] > min(p0[1], p1[1]) - 0.001) & (Q[:, 1] < max(p0[1], p1[1]) + 0.001)
        sel, Q = sel[near], Q[near]
        if not len(sel): continue
        ab = p1 - p0; u = np.clip(((Q - p0) @ ab) / (ab @ ab), 0, 1)
        dist = np.linalg.norm(Q - (p0 + u[:, None] * ab), axis=1)
        wv = width * np.sin(np.pi * u) ** 0.5
        al = smooth(wv + 0.00008, wv * 0.3, dist) * rng.uniform(*alpha)
        if weight is not None: al = al * weight[sel]
        cv.paint(idx[sel], al, colour if np.ndim(colour) == 1 else colour[sel], finish)


def dust_and_smudges(cv, t, P, dust, smudge=0.22):
    """Dust settles in the gun's own crevices; hands leave the gloss blotchy."""
    d = smooth(0.85, 0.55, t["detail"])
    cv.rgb = cv.rgb * (1 - dust * d[:, None]) + DUST * (dust * d[:, None])
    cv.gloss = cv.gloss * (1 - 0.5 * d)
    m = smooth(0.55, 0.78, fbm(mirror(P), 1 / 0.014, 3))
    cv.gloss = cv.gloss * (1 - smudge * m)


# ---------------------------------------------------------------- the painting
def raster(name, blur):
    """One of flow.py's canvases, softened by blur px."""
    return {mode: np.asarray(Image.open(STORY / f"{name}_{mode}.png").convert("RGBA").filter(ImageFilter.GaussianBlur(blur))).astype(np.float32) / 255
            for mode in ("colour", "gold", "glow")}


def sample(r, px, py):
    """The canvas's colour (premultiplied RGBA), gold and glow at pixels (px, py); nothing off it."""
    H, W = r["colour"].shape[:2]
    ok = (px >= 0) & (px < W - 1) & (py >= 0) & (py < H - 1)
    xi = np.clip(px, 0, W - 1).astype(int); yi = np.clip(py, 0, H - 1).astype(int)
    col = r["colour"][yi, xi].copy(); gold = r["gold"][yi, xi, 0].copy(); glow = r["glow"][yi, xi, :3].copy()
    for a in (col, gold, glow): a[~ok] = 0
    return col, gold, glow


def side_px(z, y):
    return (z * 1000 - SIDE[0]) * PX, (-y * 1000 - SIDE[1]) * PX


def can_px(z, th):
    """th: the angle round the suppressor's axis (0 on each side, up positive); its radius is 18 mm."""
    return (z * 1000 - CAN[0]) * PX, (-0.018 * th * 1000 - CAN[1]) * PX


def distress(P, inlay):
    """The painting worn into the surface: enamel rubs and chips more than the inlay does."""
    Pm = mirror(P)
    rub = smooth(0.58, 0.78, fbm(Pm, 1 / 0.005, 4))
    grit = vnoise(Pm, 1 / 0.0007)
    return np.clip(1 - rub * (0.75 - 0.5 * inlay) - smooth(0.82, 0.95, grit) * 0.5, 0, 1)


def lay(cv, emit, idx, P, col, gold, glow, weight):
    inlay = smooth(0.3, 0.7, gold)
    a = col[:, 3] * weight * (0.55 + 0.45 * distress(P, inlay))
    rgb = col[:, :3] / np.maximum(col[:, 3:4], 1e-3)
    cv.paint(idx, a * (1 - inlay), rgb, PAINT)
    cv.paint(idx, a * inlay, rgb, INLAY, leaf=1)
    emit[idx] += glow * weight[:, None] * (0.7 + 0.3 * distress(P, np.ones(len(P))))[:, None]


def cover(N):
    """Side faces take the painting as it is; top and bottom faces carry it on, a little thinner."""
    s = smooth(0.35, 0.7, np.abs(N[:, 0]))
    return s + (1 - s) * 0.85


# ---------------------------------------------------------------- the three textures
def metal():
    t = prep("vss")
    P, N = t["P"], t["N"]; n = len(P)
    cv = Canvas(n, SMOKE, CLEAR)
    v = fbm(mirror(P), 1 / 0.05, 3)[:, None]; cv.rgb = SMOKE * (1 - v) + SMOKE2 * v
    x, y, z = P[:, 0], P[:, 1], P[:, 2]
    rr = np.hypot(x, y - 0.048)
    can = (z > 0.318) & (z < 0.548) & (rr > 0.010) & (rr < 0.0225)   # the suppressor
    sup = np.nonzero(can)[0]; rest = np.nonzero(~can)[0]
    th = np.arctan2(y[sup] - 0.048, np.abs(x[sup]))
    emit = np.zeros((n, 3), np.float32)
    sr = raster("side", blur=0.7); cr_ = raster("can", blur=0.6)
    s_col, s_gold, s_glow = sample(sr, *side_px(z[rest], y[rest]))
    c_col, c_gold, c_glow = sample(cr_, *can_px(z[sup], th))
    lay(cv, emit, rest, P[rest], s_col, s_gold, s_glow, cover(N[rest]))
    lay(cv, emit, sup, P[sup], c_col, c_gold, c_glow, np.ones(len(sup), np.float32))
    pale = STEEL * 0.55
    q = np.c_[z[sup], 0.018 * th]
    scratches(cv, sup, q, 1, 50, (np.array([0.33, -0.026]), np.array([0.53, 0.026])), pale, BARE, alpha=(0.15, 0.5))
    scratches(cv, rest, np.c_[z[rest], y[rest]], 2, 70, (np.array([-0.03, 0.0]), np.array([0.25, 0.078])), pale, BARE, alpha=(0.15, 0.5))
    power = np.full(n, 0.5, np.float32); power[sup] = 0.25
    finish_wear(cv, t, STEEL * (0.8 + 0.6 * np.clip(t["orig"] @ [0.3, 0.6, 0.1], 0, 0.6)[:, None]), BARE,
                detail_power=power, chip_level=0.84)
    dust_and_smudges(cv, t, P, dust=0.25)
    for z0 in (0.3290, 0.5325):   # a brass hairline ring at each end of the suppressor
        cv.paint(sup, smooth(0.00045, 0.00020, np.abs(z[sup] - z0)), hexc("#b68b46"), LINE, leaf=1)
    cv.gloss = np.clip(cv.gloss, 0.05, 1)
    write("vss", t, cv, emit)


def stock():
    t = prep("vss_stock_wood")
    P, N, o = t["P"], t["N"], t["orig"]; n = len(P)
    wood = (t["soft"][:, 0] - t["soft"][:, 2] > 0.10)   # the butt pad, screws and metal stay plain
    cv = Canvas(n, SMOKE, SATIN)
    y, z = P[:, 1], P[:, 2]
    w = np.nonzero(wood)[0]
    emit = np.zeros((n, 3), np.float32)
    col, gold, glow = sample(raster("side", blur=0.9), *side_px(z[w], y[w]))
    lay(cv, emit, w, P[w], col, gold, glow, cover(N[w]))
    honey = np.clip(o * 1.1, 0, 1)
    idx = np.arange(n); side = smooth(0.55, 0.8, np.abs(N[:, 0]))
    scratches(cv, idx, np.c_[z, y], 4, 110, (np.array([-0.33, -0.08]), np.array([0.0, 0.06])), honey, (0.3, 0.045),
              length=(0.004, 0.022), spread=0.25, alpha=(0.2, 0.5), weight=side)
    keep = np.nonzero(~wood)[0]
    finish_wear(cv, t, o * 1.0, (0.18, 0.04), detail_power=0.4, chip_level=0.84)
    dust_and_smudges(cv, t, P, dust=0.3, smudge=0.1)
    cv.rgb[keep] = o[keep]; cv.gloss[keep] = 0.25; cv.f0[keep] = 0.045
    write("vss_stock_wood", t, cv, emit)


def magazine():
    t = prep("sr3m_mag")
    P, N = t["P"], t["N"]; n = len(P)
    cv = Canvas(n, SMOKE, SATIN)
    zy = P[:, [2, 1]]; c = zy.mean(0)
    _, _, vt = np.linalg.svd(zy - c, full_matrices=False)
    axis = vt[0] if vt[0][1] < 0 else -vt[0]   # down the magazine
    am = (zy - c) @ axis; bm = (zy - c) @ np.array([-axis[1], axis[0]])
    emit = np.zeros((n, 3), np.float32)
    col, gold, glow = sample(raster("side", blur=0.7), *side_px(P[:, 2], P[:, 1]))
    lay(cv, emit, np.arange(n), P, col, gold, glow, cover(N))
    scratches(cv, np.arange(n), np.c_[am, bm], 5, 60, (np.array([am.max() - 0.03, -0.02]), np.array([am.max(), 0.02])),
              STEEL * 0.6, BARE, angle=np.pi / 2, spread=0.6, alpha=(0.3, 0.8))   # the base plate meets the ground
    finish_wear(cv, t, STEEL * 0.8, BARE, detail_power=0.5, chip_level=0.80)
    dust_and_smudges(cv, t, P, dust=0.3)
    write("sr3m_mag", t, cv, emit)


if __name__ == "__main__":
    for paint in (metal, stock, magazine):
        paint(); print("painted", paint.__name__)
