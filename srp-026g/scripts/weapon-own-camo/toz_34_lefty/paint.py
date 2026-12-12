"""TOZ-34 "Lefty" (Leskov's tale of the Tula gunsmiths, 1881): the paint's four maps, painted by each
texel's place on the gun (texmap.py), over the plain TOZ-34's own maps.

A settlement gunsmith's work on an old, carried gun: steel worn white, old blue gone plum, walnut of
one blank (a solid figure sampled in 3D), brass from spent cases, brick red the one colour. One line
runs the gun at mid-height and is the tale in order (line()): the flea's hops along the stock as
gouge cuts, the oval on the receiver where it stands shod in brass (medallion()), then a straight
groove set with brass tacks (the left-hander's nails) out to the muzzle, where the line's red is the
brick dust of a muzzle scoured bare (barrels()). On the rib (rib()), in the tale's own spelling:
"our eye is that well shot-in" at the breech, "not to be cleaned with brick" by the muzzle."""
import sys
import numpy as np
from scipy import ndimage as ndi
from PIL import Image
from common import *
from lib import *

M = np.load(WORK / "maps.npz")
pos, nrm, ident, cov, grown = M["pos"], M["nrm"], M["ident"], M["cov"], M["grown"]
live = cov | grown
X, Y, Z = pos[..., 0], pos[..., 1], pos[..., 2]
orig = load("toz_34")[..., :3]; onm = load("toz_34_nmap"); osm = load("toz_34_smap")[..., 1]; ofm = load("toz_34_fmap")[..., 0]
lum = orig @ np.array([0.3, 0.59, 0.11], np.float32)
detail = np.clip(lum / np.maximum(mblur(lum, live, 5), 1e-3), 0.55, 1.6)      # pores, scratches, checkering
shade = np.clip(mblur(lum, live, 6) / np.maximum(mblur(lum, live, 50), 1e-3), 0.6, 1.25)  # baked occlusion

BARREL = [2, 3, 6, 7, 9, 15, 16, 17, 21, 36, 57, 58, 62, 64, 65, 66, 69] + list(range(45, 54))
ACTION = [10, 11, 5, 22, 33, 59, 42, 43, 54, 55, 35, 18, 29, 30, 31, 32, 39, 40, 44, 56, 60, 61, 63, 67, 68]
PINS = [24, 26, 27, 28]
sat = (orig.max(2) - orig.min(2)) / np.maximum(orig.max(2), 1e-3)
warm = mblur((orig[..., 0] > orig[..., 2] * 1.25).astype(np.float32), live, 2) > 0.5
is_barrel = np.isin(ident, BARREL) & live
is_action = np.isin(ident, ACTION) & live
is_pin = np.isin(ident, PINS) & live
is_wood = np.isin(ident, [0, 1]) & live & warm
is_pad = (np.isin(ident, [34]) | (np.isin(ident, [0]) & ~warm & (Z < -0.24))) & live
is_dark = live & ~(is_barrel | is_action | is_wood | is_pad | is_pin)      # lever, guard, triggers, safety, small parts

def P(mask): return pos[mask]

D = orig.copy(); G = osm.copy(); F = ofm.copy()
HEIGHT = np.zeros((SIZE, SIZE), np.float32)        # mm, added relief (negative = cut)
FLAT = np.zeros((SIZE, SIZE), np.float32)          # 1 = drop the plain gun's relief here

def put(mask, colour, gloss, f0, t=None):
    """Lay a material over mask (bool) with strength t (per masked texel, or None for 1)."""
    t = np.ones(mask.sum(), np.float32) if t is None else np.asarray(t, np.float32)
    D[mask] = D[mask] * (1 - t[:, None]) + np.asarray(colour, np.float32) * t[:, None]
    G[mask] = G[mask] * (1 - t) + np.asarray(gloss, np.float32) * t
    F[mask] = F[mask] * (1 - t) + np.asarray(f0, np.float32) * t

# ---------------------------------------------------------------- the line: butt to muzzle
# One line runs the whole gun at its mid-height and is the tale in order: the flea's hops as a
# row of gouge cuts ("nogotki", the folk carver's fingernail cut) along the stock, the oval where
# it is shod, then no more hops: a dead-straight groove set with the nails the left-hander forged,
# out along the barrels to the muzzle, where its brick-red filling is the brick dust itself.
from scipy.interpolate import PchipInterpolator
PATH = np.array([(-0.275, -0.075), (-0.22, -0.070), (-0.18, -0.062), (-0.13, -0.045), (-0.08, -0.027), (-0.04, -0.012),
                 (0.0, 0.004), (0.05, 0.016), (0.095, 0.0225), (0.166, 0.0225), (0.838, 0.0405)])
OVAL = (0.148, 0.0225, 0.0180, 0.0115)           # centre z, y; half-axes
HOPS_FROM, HOPS_TO, LINE_FROM = -0.257, OVAL[0] - OVAL[2] - 0.0015, OVAL[0] + OVAL[2] + 0.0015
_yc = PchipInterpolator(PATH[:, 0], PATH[:, 1])
_zt = np.linspace(-0.30, 0.86, 4000); _yt = _yc(_zt)
_st = np.concatenate([[0], np.cumsum(np.hypot(np.diff(_zt), np.diff(_yt)))])
def path_coords(z, y):
    """Arclength along the line and height above it (metres)."""
    s = np.interp(z, _zt, _st); slope = _yc(z, 1)
    return s, (y - _yc(z)) / np.sqrt(1 + slope * slope)
S_FROM, S_TO, S_LINE = (float(np.interp(v, _zt, _st)) for v in (HOPS_FROM, HOPS_TO, LINE_FROM))
N_HOPS = int(round((S_TO - S_FROM) / 0.0262)); HOP = (S_TO - S_FROM) / N_HOPS
RED = rgb(122, 50, 33)
BRASS, BRASS_DARK = rgb(132, 102, 50), rgb(70, 54, 30)


# Ribbons: where the line crosses checkering (the grip, the forend) the diamonds are cut away in a
# smooth band, as a checkerer leaves a ribbon.
def _ribbons():
    m = is_wood & (np.abs(nrm[..., 0]) > 0.3)
    p = P(m); s_, h = path_coords(p[:, 2], p[:, 1]); z = p[:, 2]
    grip = smooth(z, -0.080, -0.066) * (1 - smooth(z, 0.022, 0.034)) * (1 - smooth(np.abs(h - 0.0026), 0.0052, 0.0064))
    fore = smooth(z, 0.235, 0.25) * (1 - smooth(z, 0.415, 0.43)) * (1 - smooth(np.abs(h), 0.0040, 0.0050))
    out = np.zeros((SIZE, SIZE), np.float32); out[m] = np.maximum(grip, fore)
    return out
RIBBON = _ribbons()
PLATE_DIST = ndi.distance_transform_edt(np.isin(ident, [10, 11]) & cov) / 4.5     # mm from the side plate's edge

# ---------------------------------------------------------------- action: steel worn to the white
def action():
    m = is_action; p = P(m)
    n1 = fbm(p, 220, 4, 1); n2 = fbm(p, 900, 3, 2); n3 = fbm(p, 60, 3, 3)
    sh = shade[m]
    base = mix(rgb(60, 61, 60), rgb(96, 96, 93), smooth(n1 * 0.6 + n3 * 0.4, 0.3, 0.75))
    # patina: grey-brown film where hands do not rub (recesses, low on the plate)
    pat = smooth(n3, 0.40, 0.75) * 0.75 + smooth(1.02 - sh, 0.0, 0.25) * 0.8
    base = mix(base, rgb(54, 50, 46), np.clip(pat, 0, 1) * 0.55)
    # rust freckles
    fr = smooth(n2 * 0.55 + n1 * 0.45, 0.62, 0.72)
    base = mix(base, rgb(60, 43, 34), fr * 0.6)
    # fine handling scratches along the gun
    sc = vnoise(p, (9000, 9000, 260), 5); sc = smooth(sc, 0.80, 0.95) * smooth(vnoise(p, 300, 6), 0.35, 0.7)
    base = mix(base, rgb(128, 128, 124), sc * 0.5)
    base = base * (0.72 + 0.28 * np.clip(sh, 0.6, 1.2)[:, None])
    gloss = 0.36 + 0.22 * smooth(n1, 0.35, 0.7) - 0.2 * fr - 0.12 * np.clip(pat, 0, 1) + 0.15 * sc
    f0 = 0.20 - 0.07 * np.clip(pat, 0, 1) - 0.1 * fr + 0.05 * sc
    plate = np.isin(ident[m], [10, 11])
    base = base * np.where(plate, 1.0, np.clip(detail[m], 0.7, 1.3))[:, None]      # the factory's engraving stays on the fences
    # the old blue survives where nothing rubs: along the plate's edges, round the oval, in patches
    dist = PLATE_DIST[m]
    u = (p[:, 2] - OVAL[0]) / (OVAL[2] + 0.004); v = (p[:, 1] - OVAL[1]) / (OVAL[3] + 0.004); er = np.hypot(u, v)
    shelter = (1 - smooth(dist, 0.5, 6.0)) * (0.55 + 0.45 * smooth(fbm(p, (90, 90, 45), 3, 13), 0.3, 0.7))
    shelter = np.where(plate, shelter, 1 - smooth(sh, 0.85, 1.05))
    blue = smooth(shelter * 0.80 + fbm(p, (150, 150, 60), 4, 8) * 0.70, 0.66, 0.90)
    bcol = mix(rgb(32, 33, 38), rgb(52, 42, 38), smooth(fbm(p, 400, 2, 9), 0.4, 0.7))   # blue going plum at its edge
    base = mix(base, bcol * np.clip(sh, 0.7, 1.15)[:, None], blue * 0.9)
    gloss = gloss * (1 - blue) + (0.40 + 0.1 * n1) * blue; f0 = f0 * (1 - blue) + 0.07 * blue
    long_sc = smooth(vnoise(p, (11000, 3500, 140), 10), 0.88, 0.97) * smooth(vnoise(p, 160, 12), 0.3, 0.6)
    base = mix(base, rgb(120, 120, 116), long_sc * 0.55); gloss = gloss + 0.12 * long_sc
    put(m, base, gloss, f0)
    FLAT[m & np.isin(ident, [10, 11])] = 1.0          # the factory's small scroll goes: ours is cut there

# ---------------------------------------------------------------- dark furniture: lever, guard, triggers
def furniture():
    m = is_dark; p = P(m)
    n1 = fbm(p, 300, 4, 11)
    keep = np.clip(detail[m], 0.7, 1.5) * np.clip(shade[m], 0.7, 1.2)
    base = mix(rgb(30, 30, 33), rgb(43, 40, 39), smooth(n1, 0.35, 0.7)) * keep[:, None]
    edge = smooth(detail[m] * shade[m], 1.18, 1.5)                      # the plain texture's bright edges = wear
    base = mix(base, rgb(98, 98, 95), edge * 0.8)
    put(m, base, 0.40 + 0.15 * edge + 0.1 * n1, 0.075 + 0.1 * edge)
    mp = is_pin; put(mp, D[mp] * 0.0 + rgb(42, 44, 60) * np.clip(detail[mp], 0.8, 1.3)[:, None], 0.5, 0.12)

# ---------------------------------------------------------------- barrels: old blue, thin and plum
SCOUR_FROM = 0.772
def barrels():
    m = is_barrel; p = P(m); z = p[:, 2]; y = p[:, 1]
    n1 = fbm(p, (120, 120, 25), 4, 21); n2 = fbm(p, 500, 3, 22); n3 = fbm(p, (40, 40, 9), 3, 23)
    keep = np.clip(detail[m], 0.75, 1.4) * np.clip(shade[m], 0.75, 1.15)
    blue = mix(rgb(27, 28, 32), rgb(38, 36, 37), smooth(n1, 0.3, 0.7))
    plum = rgb(58, 44, 38)
    thin = smooth(n3 * 0.65 + n1 * 0.35, 0.42, 0.72) * (0.55 + 0.45 * smooth(z, 0.30, 0.75))   # thinner toward the muzzle
    col = mix(blue, plum, thin * 0.75)
    carry = smooth(n2, 0.62, 0.8) * thin                                  # grey steel showing through
    col = mix(col, rgb(86, 84, 80), carry * 0.5)
    col = col * keep[:, None]
    gloss = 0.34 + 0.12 * (1 - thin) + 0.1 * n2 - 0.1 * carry
    f0 = 0.065 + 0.05 * thin + 0.06 * carry
    put(m, col, gloss, f0)
    # the muzzle, scoured with crushed brick: bright bare steel, ragged edge, scratches round the bore
    ragged = SCOUR_FROM + 0.050 * (fbm(p, (70, 70, 22), 4, 31) - 0.5) + 0.020 * (fbm(p, (500, 500, 90), 3, 32) - 0.5)
    sc = smooth(z, ragged - 0.012, ragged + 0.016) * (0.80 + 0.20 * smooth(vnoise(p, (40, 40, 3500), 39), 0.2, 0.6))
    rings = vnoise(p, (30, 30, 7000), 33) * 0.6 + vnoise(p, (60, 60, 2600), 34) * 0.4
    steel = mix(rgb(96, 95, 91), rgb(140, 138, 131), smooth(rings, 0.35, 0.75))[..., :] * np.clip(shade[m], 0.8, 1.15)[:, None]
    put(m, steel, 0.42 + 0.28 * smooth(rings, 0.4, 0.8), 0.26 + 0.1 * rings, sc)
    # a haze of brick paste wiped back along the barrels, and red dust packed where a rag cannot reach
    haze = smooth(z, SCOUR_FROM - 0.12, SCOUR_FROM + 0.01) * (1 - sc * 0.8) * smooth(fbm(p, (300, 300, 40), 3, 35), 0.30, 0.65)
    put(m, rgb(104, 54, 40), 0.10, 0.04, haze * 0.50)
    crev = np.exp(-((y - 0.0405) / 0.0028) ** 2) * np.isin(ident[m], [6, 7])       # between the two barrels
    crev = np.maximum(crev, np.isin(ident[m], [15, 17, 16, 21, 62, 64, 65, 66, 69] + list(range(45, 54))) * 0.9)  # under the rib
    crev = np.maximum(crev, smooth(1.0 - shade[m], 0.05, 0.3))
    dust = crev * smooth(z, SCOUR_FROM - 0.11, SCOUR_FROM - 0.02) * (0.55 + 0.45 * smooth(vnoise(p, 1500, 36), 0.2, 0.8))
    put(m, mix(rgb(124, 60, 42), rgb(146, 80, 56), vnoise(p, 3000, 37)), 0.05, 0.035, np.clip(dust, 0, 1) * 0.92)
    grit = smooth(vnoise(p, 5200, 38), 0.86, 0.95) * sc * 0.6                       # red grit left in the scratches
    put(m, rgb(140, 66, 40), 0.08, 0.04, grit)

# ---------------------------------------------------------------- walnut, cut from one blank
def wood():
    m = is_wood; p = P(m).copy()
    # grain runs along the gun, dropping toward the butt; rings around an axis below the stock
    ang = np.radians(-9.0); c, s = np.cos(ang), np.sin(ang)
    g = np.stack([p[:, 0], p[:, 1] * c - p[:, 2] * s, p[:, 1] * s + p[:, 2] * c], 1)
    warp = fbm(g, (55, 55, 9), 4, 41) - 0.5
    r = np.hypot(g[:, 0] * 1.0 + 0.02, g[:, 1] + 0.26) + 0.045 * warp + 0.012 * (fbm(g, (140, 140, 16), 3, 42) - 0.5)
    rings = 0.5 + 0.5 * np.sin(r * 2 * np.pi / 0.0105)
    rings = smooth(rings, 0.15, 0.95)
    streak = smooth(fbm(g + [0.3, 0.1, 0], (38, 30, 4.5), 5, 43), 0.50, 0.68)            # black mineral streaks
    fiddle = 0.5 + 0.5 * np.sin(g[:, 2] * 2 * np.pi / 0.021 + 5 * warp + g[:, 1] * 40)
    pores = smooth(vnoise(g, (2600, 2600, 110), 44), 0.72, 0.9)
    col = mix(rgb(80, 47, 28), rgb(54, 30, 18), rings * 0.6)
    col = mix(col, rgb(22, 13, 9), streak * 0.8)
    col = col * (0.90 + 0.16 * fiddle[:, None] * (1 - streak[:, None]))
    col = mix(col, rgb(20, 12, 8), pores * 0.55)
    rb = RIBBON[m]
    dt = np.clip(detail[m], 0.62, 1.45) * (1 - rb) + rb; sh = np.clip(shade[m], 0.65, 1.2)
    col = col * (dt * sh)[:, None]
    # hands: oil and dirt worked in at the wrist and under the forend, rubbed pale on the comb and toe
    z, y = p[:, 2], p[:, 1]
    grime = np.maximum(smooth(z, -0.075, -0.02) * smooth(-z, -0.115, -0.07), 0)       # the hand on the wrist
    grime = np.maximum(grime, smooth(z, 0.20, 0.26) * (1 - smooth(z, 0.36, 0.44)) * smooth(-y, -0.03, -0.01) * 0.8)
    grime = np.maximum(grime, smooth(z, 0.085, 0.105) * (ident[m] == 0) * 0.9)         # oil soaked in behind the action
    grime *= 0.55 + 0.45 * fbm(p, 130, 3, 45)
    col = mix(col, rgb(20, 14, 11), np.clip(grime, 0, 1) * 0.62)
    rub = smooth(fbm(p, 90, 3, 46), 0.52, 0.75) * smooth(dt * sh, 1.0, 1.3)
    col = mix(col, rgb(116, 78, 48), rub * 0.45)
    gloss = 0.30 + 0.16 * (1 - pores) * (0.6 + 0.4 * fbm(p, 200, 2, 47)) + 0.18 * np.clip(grime, 0, 1) - 0.14 * rub
    gloss = gloss * (np.clip(0.55 + osm[m] * 1.6, 0.5, 1.25) * (1 - rb) + 0.95 * rb)
    c2, s2 = np.cos(0.5), np.sin(0.5)
    q = np.stack([p[:, 0], p[:, 1] * c2 - p[:, 2] * s2, p[:, 1] * s2 + p[:, 2] * c2], 1)
    scr = smooth(vnoise(q, (300, 7000, 110), 48), 0.93, 0.985) * smooth(vnoise(p, 45, 49), 0.45, 0.7)     # scratches across the grain
    dent = smooth(fbm(p, 520, 2, 50), 0.80, 0.86) * smooth(vnoise(p, 60, 51), 0.5, 0.75)                 # dents, dirt in them
    col = mix(col, rgb(126, 88, 56), scr * 0.5 * (1 - rb)); col = mix(col, rgb(18, 12, 9), dent * 0.6)
    gloss = gloss * (1 - 0.5 * scr) * (1 - 0.6 * dent)
    HEIGHT[m] += -0.10 * scr - 0.18 * dent
    put(m, col, gloss, 0.04)
    FLAT[m] = np.maximum(FLAT[m], rb)
    edge = smooth(rb, 0.15, 0.5) * (1 - smooth(rb, 0.5, 0.9))                 # the ribbon's two border cuts
    HEIGHT[m] += -0.25 * edge
    D[m] = D[m] * (1 - 0.35 * edge)[:, None]

def line():
    side = live & np.isin(ident, [0, 1, 10, 11, 6, 7]) & (np.abs(nrm[..., 0]) > 0.35)
    side &= ~is_pad
    p = P(side); z, y = p[:, 2], p[:, 1]
    facing = smooth(np.abs(nrm[side][:, 0]), 0.35, 0.6)
    s, h = path_coords(z, y)
    h = h + 0.00035 * (vnoise(np.stack([s, s * 0, s * 0], 1), 55, 61) - 0.5)        # the hand wanders
    woodm = is_wood[side]; steel = ~woodm
    cut = np.zeros(len(p), np.float32); red = np.zeros(len(p), np.float32)
    brass = np.zeros(len(p), np.float32); dome = np.zeros(len(p), np.float32)
    aa = 0.00016
    # hops: crescent gouge cuts, a punched dot where each lands
    rng = np.random.default_rng(7)
    k = np.floor((s - S_FROM) / HOP).astype(int); t = (s - S_FROM) / HOP - k
    live_hop = (k >= 0) & (k < N_HOPS)
    kk = np.clip(k, 0, N_HOPS - 1)
    amp = np.linspace(0.0098, 0.0060, N_HOPS) * rng.uniform(0.9, 1.1, N_HOPS)
    amp[-2] *= 0.78; amp[-1] *= 0.55                                               # the dance winds down
    wid = np.linspace(0.0030, 0.0021, N_HOPS) * rng.uniform(0.85, 1.15, N_HOPS)
    arch = np.sin(np.pi * np.clip(t, 0, 1))
    top = amp[kk] * arch ** 0.85; thick = wid[kk] * arch ** 1.25
    inside = smooth(h, top - thick - aa, top - thick + aa) * (1 - smooth(h, top - aa, top + aa))
    prof = np.clip(1 - np.abs((h - (top - thick * 0.42)) / np.maximum(thick * 0.58, 1e-5)), 0, 1) ** 0.7   # deepest off-centre, as a gouge leaves it
    cut = np.maximum(cut, inside * prof * live_hop * (arch > 0.12))
    ds = (s - S_FROM) - np.round((s - S_FROM) / HOP) * HOP
    kd = np.round((s - S_FROM) / HOP); dot_ok = (kd >= 0) & (kd <= N_HOPS - 0)
    r = np.hypot(ds, h + 0.0002)
    cut = np.maximum(cut, (1 - smooth(r, 0.00075, 0.00105)) * dot_ok * (kd < N_HOPS))
    # after the oval: the straight groove and the nails
    on_line = s >= S_LINE
    scoured = smooth(z, SCOUR_FROM - 0.01, SCOUR_FROM + 0.02)
    half = np.where(woodm, 0.00080, 0.00072)
    groove = (1 - smooth(np.abs(h), half - aa, half + aa)) * on_line
    cut = np.maximum(cut, groove * np.clip(1 - np.abs(h) / half, 0, 1) ** 0.5)
    dn = (s - S_LINE - HOP * 0.5); kn = np.round(dn / HOP); rn = np.hypot(dn - kn * HOP, h)
    nail_wood = (1 - smooth(rn, 0.00150, 0.00172)) * on_line * woodm * (kn >= 0)
    nail_steel = (1 - smooth(rn, 0.00085, 0.00105)) * on_line * steel * (kn >= 0)
    is_plate = np.isin(ident[side], [10, 11])
    brass = np.maximum(nail_wood, nail_steel * is_plate)                            # tacks in wood, brass set in the action
    dome = nail_wood * np.sqrt(np.clip(1 - (rn / 0.00172) ** 2, 0, 1)) * 0.55
    punch = nail_steel * ~is_plate                                                  # on the barrels: punch marks
    cut = np.maximum(cut * (1 - brass), punch)
    cut *= facing
    # brick-red rubbed into every cut; worn off the proud edges, lost where the muzzle was scoured
    keep = 0.55 + 0.45 * smooth(fbm(p, 420, 3, 62), 0.3, 0.7)
    red = smooth(cut, 0.12, 0.5) * keep * (1 - 0.85 * scoured)
    bleed = smooth(cut, 0.0, 0.25) * woodm * 0.35 * keep                           # stain crept into the grain
    red = np.maximum(red, bleed)
    # write
    depth = np.where(woodm, 0.70, 0.22)                                            # mm
    HEIGHT[side] += -cut * depth + dome
    colour = D[side]
    colour = colour * (1 - 0.55 * smooth(cut, 0.05, 0.6))[:, None]                 # shadow of the cut
    colour = mix(colour, RED * (0.8 + 0.4 * vnoise(p, 2600, 63))[:, None], red * 0.92)
    colour = mix(colour, rgb(150, 76, 48), scoured * smooth(cut, 0.3, 0.7) * 0.55)  # grit in the groove on bare steel
    bt = smooth(vnoise(p, 900, 64), 0.3, 0.8)
    bcol = mix(BRASS, BRASS_DARK, 0.35 * bt + 0.5 * smooth(rn / 0.00172, 0.72, 1.0) * woodm)
    colour = mix(colour, bcol, brass)
    ring = smooth(rn, 0.00172, 0.0019) * (1 - smooth(rn, 0.0021, 0.0027)) * on_line * woodm * (kn >= 0)
    colour = colour * (1 - 0.45 * ring)[:, None]                                    # grime round each tack
    D[side] = colour
    G[side] = G[side] * (1 - 0.7 * red) + 0.10 * 0.7 * red
    G[side] = G[side] * (1 - brass) + (0.38 + 0.2 * (1 - bt)) * brass
    F[side] = F[side] * (1 - 0.6 * red) + 0.04 * 0.6 * red
    F[side] = F[side] * (1 - brass) + 0.24 * brass
    FLAT[side] = np.maximum(FLAT[side], np.maximum(smooth(cut, 0, 0.2), brass) * 0.8)

# ---------------------------------------------------------------- the oval: the flea, shod
def _flea_layers(S=40):
    """Drawn in millimetres about the oval's centre, x toward the muzzle: masks at S px/mm."""
    from PIL import ImageDraw
    Wm, Hm = 40.0, 27.0
    def new(): return Image.new("L", (int(Wm * S), int(Hm * S)), 0)
    def px(x, y): return ((x + Wm / 2) * S, (Hm / 2 - y) * S)
    def ell(d, cx, cy, a, b, fill=255): d.ellipse([px(cx - a, cy + b), px(cx + a, cy - b)], fill=fill)
    def stroke(d, pts, widths, fill=255):
        for (p0, p1), w in zip(zip(pts[:-1], pts[1:]), widths):
            d.line([px(*p0), px(*p1)], fill=fill, width=max(1, int(w * S)))
            for q in (p0, p1): ell(d, q[0], q[1], w / 2, w / 2, fill)
    k, dy = 0.82, 1.0
    def T(pts): return [(x * k, y * k + dy) for x, y in pts]
    body, cutl, brass, ground, border = new(), new(), new(), new(), new()
    db, dc, dbr, dg, dbo = (ImageDraw.Draw(i) for i in (body, cutl, brass, ground, border))
    ell(dbo, 0, 0, 18.0, 11.5); ell(dbo, 0, 0, 17.5, 11.0, 0)                 # the oval's outline cut
    n = 66
    for i in range(n):                                                         # a ring of punched beads
        a = 2 * np.pi * i / n; ell(dbo, 16.75 * np.cos(a), 10.3 * np.sin(a), 0.36, 0.36)
    ell(dg, 0, 0, 15.7, 9.6)                                                   # the sunk ground
    far = [[(7.2, -2.2), (9.0, -5.0), (9.2, -7.2), (10.6, -8.0)], [(4.6, -2.6), (1.6, -5.0), (0.2, -7.2), (1.4, -8.0)],
           [(2.8, -2.8), (-2.6, -4.6), (-5.6, -7.2), (-8.8, -8.0)]]
    for leg in far: stroke(db, T(leg), [0.42 * k] * 3)
    near = [([(6.8, -1.6), (7.6, -3.8), (10.4, -4.6), (11.0, -7.0), (12.8, -8.0)], [1.0, 0.9, 0.6, 0.45]),
            ([(5.0, -2.0), (4.4, -4.8), (1.6, -6.0), (2.8, -7.5), (4.8, -8.0)], [1.0, 0.95, 0.6, 0.45]),
            ([(3.2, -2.0), (1.6, -5.0), (-4.8, -3.0), (-8.6, -7.0), (-12.2, -8.0)], [1.3, 1.8, 0.8, 0.5])]
    for cx, cy, a, b in ((-3.6, 2.2, 7.6, 4.7), (4.6, 1.5, 2.7, 3.9), (8.1, 0.8, 2.0, 2.4)):
        c = T([(cx, cy)])[0]; ell(db, c[0], c[1], a * k, b * k)
    db.polygon([px(*q) for q in T([(-9.0, 4.6), (-12.4, 3.6), (-9.6, 0.6)])], fill=255)          # the tail's tip
    db.polygon([px(*q) for q in T([(9.2, 2.6), (10.9, -0.2), (9.0, -1.8), (8.0, 0.0)])], fill=255)  # the sloped brow
    stroke(db, T([(9.6, -1.2), (10.5, -3.6)]), [0.4 * k]); stroke(db, T([(8.7, -1.6), (9.0, -3.9)]), [0.4 * k])  # mouthparts
    for xs in (-9.4, -7.4, -5.4, -3.4, -1.4, 0.6, 2.4):                        # the abdomen's plates
        hh = 4.7 * np.sqrt(max(0.0, 1 - ((xs + 3.6) / 7.6) ** 2)) * 0.97
        pts = [(xs - 0.75 * (1 - (t * 2 - 1) ** 2), 2.2 + hh * (1 - 2 * t)) for t in np.linspace(0, 1, 9)]
        stroke(dc, T(pts), [0.26] * 8)
    stroke(dc, T([(6.2, 4.2), (6.6, -1.4)]), [0.26]); stroke(dc, T([(3.0, 4.9), (3.2, -1.6)]), [0.22])
    c = T([(8.9, 1.2)])[0]; ell(dc, c[0], c[1], 0.34, 0.34)                    # the eye
    stroke(dc, T([(7.4, 1.9), (8.0, 0.5)]), [0.24])                            # the antenna in its groove
    legs = new(); dl = ImageDraw.Draw(legs); halo = new(); dh = ImageDraw.Draw(halo)
    for pts, w in near:
        stroke(dh, T(pts), [x * k + 0.55 for x in w]); stroke(dl, T(pts), [x * k for x in w])
    la, ha = np.asarray(legs, np.float32) / 255, np.asarray(halo, np.float32) / 255
    ba, ca = np.asarray(body, np.float32) / 255, np.asarray(cutl, np.float32) / 255
    ca = np.maximum(ca * (1 - ha), (ha - la) * ba)                              # each near leg cut clear of the body behind it
    body = Image.fromarray((np.maximum(ba, la) * 255).astype(np.uint8)); cutl = Image.fromarray((ca * 255).astype(np.uint8))
    dc = ImageDraw.Draw(cutl)
    for pts, w in near[2:]:                                                    # a cut down the thick hind thigh
        (x0, y0), (x1, y1) = T(pts[1:3]); stroke(dc, [(x0 * .75 + x1 * .25, y0 * .75 + y1 * .25), (x0 * .2 + x1 * .8, y0 * .2 + y1 * .8)], [0.18])
    feet = [T([leg[-1]])[0] for leg in far] + [T([pts[-1]])[0] for pts, _ in near]
    for fx, fy in feet: ell(dbr, fx + 0.1, fy - 0.25, 0.80, 0.62)              # six shoes
    gy = -9.15 * k + dy
    stroke(dc, [(-10.5, gy), (11.0, gy)], [0.24])
    out = {}
    for name, im in (("body", body), ("cut", cutl), ("brass", brass), ("ground", ground), ("border", border)):
        a = np.asarray(im, np.float32) / 255
        out[name] = ndi.gaussian_filter(a, S / 4.5 * 0.42)
    return out, S, Wm, Hm

def medallion():
    L, S, Wm, Hm = _flea_layers()
    m = np.isin(ident, [10, 11]) & live
    p = P(m); u = (p[:, 2] - OVAL[0]) * 1000; v = (p[:, 1] - OVAL[1]) * 1000
    inb = (np.abs(u) < Wm / 2 - 0.1) & (np.abs(v) < Hm / 2 - 0.1)
    cx = np.clip((u + Wm / 2) * S, 0, Wm * S - 1.001); cy = np.clip((Hm / 2 - v) * S, 0, Hm * S - 1.001)
    def samp(a): return ndi.map_coordinates(a, [cy, cx], order=1) * inb
    body, cutl, brass, ground, border = (samp(L[k]) for k in ("body", "cut", "brass", "ground", "border"))
    brass = smooth(brass, 0.3, 0.7); body = smooth(body, 0.35, 0.65); ground = smooth(ground, 0.35, 0.65)
    sunk = ground * (1 - body) * (1 - brass)
    cut = np.maximum(border, cutl * body)
    cut = np.maximum(cut, cutl * (1 - body) * 0.9)                              # the ground line
    HEIGHT[m] += -0.28 * sunk - 0.20 * smooth(cut, 0.1, 0.6) + 0.10 * brass
    col = D[m]
    keep = 0.45 + 0.55 * smooth(fbm(p, 380, 3, 71), 0.25, 0.65)                 # the red wears off in patches
    redc = RED * (0.85 + 0.3 * vnoise(p, 2400, 72))[:, None]
    col = mix(col, rgb(34, 31, 30), sunk * 0.85)                                # the bare sunk ground: dark, unpolished
    col = mix(col, redc, sunk * keep * 0.95)
    bright = body * (1 - smooth(cut, 0.1, 0.5))
    col = mix(col, rgb(124, 124, 120), bright * 0.75)                           # the flea stands proud and is rubbed bright
    col = col * (1 - 0.6 * smooth(cut, 0.1, 0.6))[:, None]
    col = mix(col, RED * 0.8, smooth(border, 0.2, 0.6) * 0.5 * keep)            # red left in the outline and the beads
    bt = smooth(vnoise(p, 1200, 73), 0.3, 0.8)
    col = mix(col, mix(BRASS * 1.08, BRASS_DARK, 0.3 * bt), brass)
    D[m] = col
    G[m] = G[m] * (1 - sunk) + (0.10 + 0.05 * (1 - keep)) * sunk
    G[m] = G[m] + 0.2 * bright * (1 - sunk); G[m] = G[m] * (1 - brass) + 0.48 * brass
    F[m] = F[m] * (1 - sunk * 0.85) + 0.04 * sunk * 0.85
    F[m] = F[m] + 0.06 * bright; F[m] = F[m] * (1 - brass) + 0.26 * brass
    # a single border cut round the plate, as the action filer's own line
    isl = np.isin(ident, [10, 11]) & cov
    dist = ndi.distance_transform_edt(isl) / 4.5                                # mm from the plate's edge
    bl = (smooth(dist, 1.5, 1.75) * (1 - smooth(dist, 2.0, 2.25)))[m]
    HEIGHT[m] += -0.18 * bl
    D[m] = D[m] * (1 - 0.5 * bl)[:, None]

# ---------------------------------------------------------------- the rib: two lines from the tale
# Cut along the sighting rib in the tale's own spelling (1881) and filled with white, as markings are.
# At the breech, where the eye lies: "...our eye is that well shot-in" (the masters had no microscope).
# By the muzzle, the left-hander's dying message as a maker's caution: "not to be cleaned with brick";
# the brick has scoured half of it away.
from common import FONT
def _text(text, cap_mm, S=24, track=0.14):
    from PIL import ImageFont, ImageDraw
    f = ImageFont.truetype(FONT, int(cap_mm * S / 0.70))
    widths = [f.getlength(ch) for ch in text]; gap = cap_mm * S * track
    Wt = int(sum(widths) + gap * len(text)) + 8; Ht = int(cap_mm * S * 1.9)
    im = Image.new("L", (Wt, Ht), 0); d = ImageDraw.Draw(im); x = 4
    for ch, w in zip(text, widths):
        d.text((x, Ht * 0.80), ch, font=f, fill=255, anchor="ls"); x += w + gap
    return np.asarray(im, np.float32) / 255, S, Ht * 0.80 - cap_mm * S / 2          # image, px per mm, the row of the caps' middle

def rib():
    m = (ident == 2) & live & (nrm[..., 1] > 0.5)
    p = P(m); z, x = p[:, 2], p[:, 0]
    cut = np.zeros(len(p), np.float32)
    for text, z0, cap in (("У НАСЪ ТАКЪ ГЛАЗЪ ПРИСТРѢЛЯВШИ", 0.152, 4.3), ("КИРПИЧОМЪ НЕ ЧИСТИТЬ", 0.722, 4.3)):
        img, S, mid = _text(text, cap)
        img = ndi.gaussian_filter(img, (S / 4.75 * 0.4, S / 2.87 * 0.4))
        col = (z - z0) * 1000 * S; row = mid - x * 1000 * S                        # letters' tops toward the gun's left
        ok = (col >= 0) & (col < img.shape[1] - 1) & (row >= 0) & (row < img.shape[0] - 1)
        cut = np.maximum(cut, ndi.map_coordinates(img, [np.clip(row, 0, img.shape[0] - 1), np.clip(col, 0, img.shape[1] - 1)], order=1) * ok)
        print("rib text", text, "z %.3f .. %.3f" % (z0, z0 + img.shape[1] / S / 1000))
    cut = smooth(cut, 0.25, 0.7)
    scoured = smooth(D[m].mean(1), 0.30, 0.42)                                    # where the brick has been
    keep = (0.35 + 0.65 * smooth(fbm(p, (500, 500, 220), 3, 81), 0.3, 0.65)) * (1 - 0.9 * scoured)
    HEIGHT[m] += -0.22 * cut
    col = D[m] * (1 - 0.5 * cut)[:, None]
    col = mix(col, rgb(152, 145, 128), cut * keep * 0.8)
    col = mix(col, rgb(120, 60, 40), cut * scoured * 0.45)                        # brick grit lodged in the letters
    D[m] = col; G[m] = G[m] * (1 - cut * keep) + 0.12 * cut * keep; F[m] = F[m] * (1 - cut * keep) + 0.04 * cut * keep
    FLAT[m] = np.maximum(FLAT[m], cut)

# ---------------------------------------------------------------- normal map
def normals():
    pu, pv, tan, bit = M["pu"], M["pv"], M["tan"], M["bit"]
    h = HEIGHT * 1e-3
    h = ndi.gaussian_filter(h, 0.6)
    hu = (np.roll(h, -1, 1) - np.roll(h, 1, 1)) / 2; hv = (np.roll(h, -1, 0) - np.roll(h, 1, 0)) / 2
    same = (np.roll(ident, -1, 1) == np.roll(ident, 1, 1)); hu *= same
    same = (np.roll(ident, -1, 0) == np.roll(ident, 1, 0)); hv *= same
    a = (pu * pu).sum(2); b = (pu * pv).sum(2); c = (pv * pv).sum(2); det = np.maximum(a * c - b * b, 1e-18)
    gu = (c * hu - b * hv) / det; gv = (-b * hu + a * hv) / det
    grad = pu * gu[..., None] + pv * gv[..., None]
    n = nrm - grad; n /= np.maximum(np.linalg.norm(n, axis=2, keepdims=True), 1e-9)
    tt = (tan * tan).sum(2); tb = (tan * bit).sum(2); bb = (bit * bit).sum(2); d2 = np.maximum(tt * bb - tb * tb, 1e-9)
    nt = (n * tan).sum(2); nb = (n * bit).sum(2)
    xn = (bb * nt - tb * nb) / d2; yn = (-tb * nt + tt * nb) / d2
    xn[~live] = 0; yn[~live] = 0
    xo = onm[..., 3] * 2 - 1; yo = onm[..., 1] * 2 - 1
    flat = ndi.gaussian_filter(FLAT, 1.0)
    x = np.clip(xo * (1 - flat) + xn, -0.98, 0.98); y = np.clip(yo * (1 - flat) + yn, -0.98, 0.98)
    out = np.zeros((SIZE, SIZE, 4), np.float32); out[..., 1] = y * .5 + .5; out[..., 3] = x * .5 + .5
    return out

def finish():
    Dm, Gm, Fm = D.copy(), G.copy(), F.copy()
    return Dm, Gm, Fm

def save(tag="lefty"):
    out = WORK / "out"; out.mkdir(exist_ok=True)
    Image.fromarray((np.clip(D, 0, 1) * 255 + .5).astype(np.uint8)).save(out / f"{tag}.png")
    Image.fromarray((np.clip(np.dstack([G, G, G]), 0, 1) * 255 + .5).astype(np.uint8)).save(out / f"{tag}_smap.png")
    Image.fromarray((np.clip(np.dstack([F, F, F]), 0, 1) * 255 + .5).astype(np.uint8)).save(out / f"{tag}_fmap.png")
    Image.fromarray((np.clip(normals(), 0, 1) * 255 + .5).astype(np.uint8), "RGBA").save(out / f"{tag}_nmap.png")

if __name__ == "__main__":
    action(); furniture(); barrels(); wood(); line(); medallion(); rib()
    save()
    print("classes", {k: int(v.sum()) for k, v in dict(barrel=is_barrel, action=is_action, wood=is_wood, pad=is_pad, dark=is_dark).items()})
