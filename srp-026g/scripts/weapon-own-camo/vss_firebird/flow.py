"""The painting: one abstract picture over the whole gun. Brush strokes follow one flow field from the
muzzle to the butt; their colour carries the tale (fire at the muzzle, embers, smoke, night, the
orchard's dark gold at the butt); the figures (the firebird, the grey wolf with Ivan, the raven, the
apple tree) are formed by the strokes bending to their shapes; ember threads leave the bird and drift
back through all of it. Writes <work>/story/{side,can}_{colour,gold,glow}.png at PX px/mm (common.py's
canvases); paint.py lays them on the gun."""
import io
import re
import numpy as np
from PIL import Image, ImageDraw, ImageFilter
import cairosvg
import art as A
from common import WORK, PX, SIDE, CAN

D = np.load(WORK / "maps.npz")
STORY = WORK / "story"
FP = 2           # the flow field's and the masks' px per mm
RNG = np.random.default_rng(11)


def hexc(h): return np.array([int(h[i:i + 2], 16) for i in (1, 3, 5)], float)


def material_mask(box):
    """Where the gun has side-facing surface, in canvas mm, at FP px/mm (the side canvas)."""
    x0, y0, w, h = box
    m = np.zeros((h * FP, w * FP), np.uint8)
    for name in ("vss_s", "vss_stock_s", "sr3_mag_s"):
        c = D[name + "_cov"] == 1; P = D[name + "_pos"][c]; N = D[name + "_nrm"][c]
        k = np.abs(N[:, 0]) > 0.35
        if name == "vss_s":
            k &= ~((P[:, 2] > 0.318) & (np.hypot(P[:, 0], P[:, 1] - 0.048) > 0.010))
        P = P[k]
        X = ((P[:, 2] * 1000 - x0) * FP).astype(int); Y = ((-P[:, 1] * 1000 - y0) * FP).astype(int)
        ok = (X >= 0) & (X < m.shape[1]) & (Y >= 0) & (Y < m.shape[0])
        m[Y[ok], X[ok]] = 255
    im = Image.fromarray(m).filter(ImageFilter.MaxFilter(5)).filter(ImageFilter.MaxFilter(5))
    return np.asarray(im) > 0


def svg_mask(items, box, scale=FP):
    """A figure's silhouette from art's drawing calls, white on black at `scale` px/mm."""
    x0, y0, w, h = box
    body = "".join(el for _, el in items if el)
    body = re.sub(r'fill="(?!none)[^"]*"', 'fill="#ffffff"', body)
    body = re.sub(r'stroke="[^"]*"', 'stroke="#ffffff"', body)
    svg = (f'<svg xmlns="http://www.w3.org/2000/svg" width="{w * scale}" height="{h * scale}" viewBox="{x0} {y0} {w} {h}">'
           f'<rect x="{x0}" y="{y0}" width="{w}" height="{h}" fill="#000"/>{body}</svg>')
    im = Image.open(io.BytesIO(cairosvg.svg2png(bytestring=svg.encode()))).convert("L")
    return np.asarray(im).astype(np.float32) / 255


def shape(draw, transform, box):
    """The mask of one of art's silhouettes, placed by an SVG transform."""
    s = A.Scene(); draw(s.group(transform))
    return svg_mask(s.items, box)


def smooth_noise(shape, cell_px, seed):
    r = np.random.default_rng(seed)
    gh, gw = max(2, int(shape[0] / cell_px) + 3), max(2, int(shape[1] / cell_px) + 3)
    small = Image.fromarray(r.standard_normal((gh, gw)).astype(np.float32), "F")
    big = small.resize((int(gw * cell_px), int(gh * cell_px)), Image.BICUBIC)
    return np.asarray(big)[:shape[0], :shape[1]]


def blur(a, mm):
    """Gaussian blur of a float field, separable."""
    sig = mm * FP; r = int(3 * sig) + 1
    k = np.exp(-0.5 * (np.arange(-r, r + 1) / sig) ** 2); k /= k.sum()
    a = a.astype(np.float32)
    a = np.apply_along_axis(lambda v: np.convolve(np.pad(v, r, mode="edge"), k, "valid"), 1, a)
    a = np.apply_along_axis(lambda v: np.convolve(np.pad(v, r, mode="edge"), k, "valid"), 0, a)
    return a


def cell(box, a, p):
    """a's element (a field at FP px/mm over box) under canvas point p."""
    x0, y0, w, h = box
    return a[int(np.clip((p[1] - y0) * FP, 0, a.shape[0] - 1)), int(np.clip((p[0] - x0) * FP, 0, a.shape[1] - 1))]


def cells(box, a, c):
    """a's elements under the canvas points c (n, 2)."""
    x0, y0, w, h = box
    i = np.clip(((c[:, 1] - y0) * FP).astype(int), 0, a.shape[0] - 1)
    j = np.clip(((c[:, 0] - x0) * FP).astype(int), 0, a.shape[1] - 1)
    return a[i, j]


class Field:
    """The flow: from the muzzle to the butt (-x), swirling, bending along the figures' contours."""
    def __init__(self, box, figures, seed):
        x0, y0, w, h = box
        self.box = box; shape = (int(h * FP), int(w * FP))
        psi = smooth_noise(shape, 60 * FP, seed) * 1.0 + smooth_noise(shape, 26 * FP, seed + 1) * 0.25
        gy, gx = np.gradient(psi)
        vx, vy = gy * FP * 14, -gx * FP * 14   # the swirl (curl of psi), scaled to ~1
        fx, fy = -1.0 + 0.45 * vx, 0.45 * vy
        for m in figures:  # along each figure's contour, the strokes follow it
            s = blur(m, 1.4); gy2, gx2 = np.gradient(s)
            mag = np.hypot(gx2, gy2); tx, ty = -gy2, gx2
            sign = np.sign(tx * fx + ty * fy + 1e-9)
            k = np.clip(mag * FP * 5, 0, 1) * 2.6
            fx = fx + k * sign * tx / np.maximum(mag, 1e-9); fy = fy + k * sign * ty / np.maximum(mag, 1e-9)
        n = np.maximum(np.hypot(fx, fy), 1e-6)
        self.fx, self.fy = fx / n, fy / n

    def trace(self, p, length, step=0.45):
        pts = [np.array(p, float)]
        for _ in range(int(length / step)):
            q = pts[-1]
            pts.append(q + np.array((cell(self.box, self.fx, q), cell(self.box, self.fy, q))) * step)
        return np.array(pts)


# ------------------------------------------------------------------ the tale as colour along the gun
STOPS = [  # (z mm, [(colour, weight)...])
    (560, [("#2a0a08", 3), ("#5a140e", 3), ("#8a2214", 2), ("#c8401c", 1)]),
    (460, [("#5a140e", 2), ("#8a2214", 3), ("#c8401c", 2), ("#2a0a08", 2)]),
    (360, [("#a8291b", 3), ("#d8471d", 2), ("#6a1810", 2), ("#f08a2c", 1)]),
    (270, [("#a8291b", 2), ("#5a1a14", 3), ("#3b3436", 2), ("#d8471d", 1)]),
    (170, [("#4a4246", 3), ("#6e6870", 2), ("#2a2630", 2), ("#7a2418", 1)]),
    (60, [("#2c2c3c", 3), ("#3d4058", 2), ("#565a70", 1), ("#1c1b26", 2)]),
    (-60, [("#1d1f36", 3), ("#2b2f52", 2), ("#3d3368", 1), ("#141420", 2)]),
    (-190, [("#1f1a30", 2), ("#2e1c2a", 2), ("#3a2a22", 2), ("#6a4a1e", 1)]),
    (-320, [("#2a2016", 2), ("#4a3214", 2), ("#8a6424", 1), ("#c9952e", 1)]),
]
STOP_Z = np.array([s[0] for s in STOPS])


def palette(z, pal_jitter):
    zz = np.clip(z + pal_jitter, STOP_Z[-1], STOP_Z[0])
    k = np.searchsorted(-STOP_Z, -zz); k = int(np.clip(k, 1, len(STOPS) - 1))
    a, b = STOPS[k - 1], STOPS[k]
    u = (a[0] - zz) / (a[0] - b[0])
    src = a if RNG.random() > u else b
    cols, wts = zip(*src[1]); wts = np.array(wts, float)
    return hexc(cols[RNG.choice(len(cols), p=wts / wts.sum())])


def heat(z):
    """How hot the painting is here (drives glow): the bird's end burns, the butt is cold."""
    return float(np.clip((z - 150) / 360, 0, 1))


class Figure:
    """A region of the painting with its own colours; halo < 0 darkens the ground round it, > 0 lightens."""
    def __init__(self, mask, cols, glow=0.0, gold=0.0, halo=-0.55):
        self.mask, self.cols, self.glow, self.gold = mask, cols, glow, gold
        self.halo = np.clip(blur(mask, 2.2) * 1.6 - mask, 0, 1) * halo


class Painter:
    """The canvas's three rasters: colour (RGBA), gold (where a stroke is inlay), glow (emission)."""
    def __init__(self, box):
        x0, y0, w, h = box
        self.box = box; size = (int(w * PX), int(h * PX))
        self.col = Image.new("RGBA", size, (0, 0, 0, 0)); self.gold = Image.new("L", size, 0); self.glow = Image.new("RGB", size, (0, 0, 0))
        self.halo = Image.new("RGB", size, (0, 0, 0))   # soft light round the threads, under their own glow
        self.dc, self.dg, self.dl, self.dh = (ImageDraw.Draw(i) for i in (self.col, self.gold, self.glow, self.halo))

    def px(self, pts):
        x0, y0, w, h = self.box
        return [((x - x0) * PX, (y - y0) * PX) for x, y in pts]

    def stroke(self, c, w0, colour, gold=False, glow=None, kind="comma"):
        if len(c) < 3: return
        d = np.gradient(c, axis=0); d /= np.maximum(np.linalg.norm(d, axis=1, keepdims=True), 1e-9)
        n = np.c_[-d[:, 1], d[:, 0]]; t = np.linspace(0, 1, len(c))
        if kind == "comma": wv = w0 * np.sqrt(np.clip(np.sin(np.pi * np.minimum(t / 0.25, 1) / 2), 0, 1)) * (1 - t) ** 0.9
        elif kind == "lens": wv = w0 * np.sin(np.pi * t) ** 0.7
        else: wv = w0 * (1 - 0.6 * t)  # taper
        wv = np.maximum(wv, 0.02)
        poly = self.px(np.vstack([c + n * wv[:, None], (c - n * wv[:, None])[::-1]]))
        rgb = tuple(int(v) for v in np.clip(colour, 0, 255))
        self.dc.polygon(poly, fill=rgb + (255,))
        self.dg.polygon(poly, fill=255 if gold else 0)
        self.dl.polygon(poly, fill=tuple(int(v) for v in np.clip(glow, 0, 255)) if glow is not None else (0, 0, 0))

    def glow_only(self, c, w0, colour):
        """Light without paint: a wider soft line in the emission map alone."""
        if len(c) < 3: return
        d = np.gradient(c, axis=0); d /= np.maximum(np.linalg.norm(d, axis=1, keepdims=True), 1e-9)
        n = np.c_[-d[:, 1], d[:, 0]]; t = np.linspace(0, 1, len(c))
        wv = np.maximum(w0 * (1 - 0.5 * t), 0.05)
        poly = self.px(np.vstack([c + n * wv[:, None], (c - n * wv[:, None])[::-1]]))
        self.dh.polygon(poly, fill=tuple(int(v) for v in np.clip(colour, 0, 255)))

    def outline(self, items, opacity=0.9):
        """The figures' own lines, faint over the strokes that form them."""
        x0, y0, w, h = self.box
        body = "".join(el for _, el in items if el)
        svg = (f'<svg xmlns="http://www.w3.org/2000/svg" width="{w * PX}" height="{h * PX}" viewBox="{x0} {y0} {w} {h}">'
               f'<g opacity="{opacity}">{body}</g></svg>')
        im = Image.open(io.BytesIO(cairosvg.svg2png(bytestring=svg.encode()))).convert("RGBA")
        self.col = Image.alpha_composite(self.col, im)
        self.gold = Image.fromarray(np.maximum(np.asarray(self.gold), np.asarray(im.split()[3])).astype(np.uint8))

    def save(self, name):
        soft = self.halo.filter(ImageFilter.GaussianBlur(PX * 0.6))
        glow = Image.fromarray(np.maximum(np.asarray(self.glow), np.asarray(soft)).astype(np.uint8))
        STORY.mkdir(exist_ok=True)
        self.col.save(STORY / f"{name}_colour.png"); self.gold.convert("RGBA").save(STORY / f"{name}_gold.png")
        glow.convert("RGBA").save(STORY / f"{name}_glow.png")


def seeds(mask, spacing, box, keep=1.0):
    x0, y0, w, h = box
    out = []
    for yy in np.arange(y0, y0 + h, spacing):
        for xx in np.arange(x0, x0 + w, spacing):
            p = (xx + RNG.uniform(0, spacing), yy + RNG.uniform(0, spacing))
            i = int((p[1] - y0) * FP); j = int((p[0] - x0) * FP)
            if 0 <= i < mask.shape[0] and 0 <= j < mask.shape[1] and mask[i, j] and RNG.random() < keep:
                out.append(p)
    RNG.shuffle(out)
    return out


def paint_canvas(box, mask, figures, field, filaments_from):
    P = Painter(box)
    pal_j = smooth_noise(mask.shape, 22 * FP, 99) * 28  # the palette's boundaries meander

    def colour_at(p, level):
        f, wgt = max(((f, cell(box, f.mask, p)) for f in figures), key=lambda t: t[1])
        if wgt > 0.5:
            c = hexc(f.cols[RNG.integers(len(f.cols))])
            return c * (0.55 if level == 0 else 1.0 if level == 1 else 1.25), f
        c = palette(p[0], cell(box, pal_j, p))
        c = c * (0.5 if level == 0 else 0.95 if level == 1 else 1.3)
        for f in figures:
            h = cell(box, f.halo, p)
            c = c * (1 + h) if h < 0 else c + (np.array([200, 196, 188]) - c) * h * 0.5
        return c, None

    def member(c):
        """Which figure each point of a stroke is in (-1: none)."""
        out = np.full(len(c), -1)
        best = np.zeros(len(c))
        for k, f in enumerate(figures):
            v = cells(box, f.mask, c); take = (v > 0.5) & (v > best)
            out[take] = k; best[take] = v[take]
        return out

    # each figure first laid in flat in its darkest colour, so the strokes that form it leave no holes
    for f in figures:
        m = Image.fromarray((np.clip(f.mask, 0, 1) * 255).astype(np.uint8)).resize(P.col.size, Image.BILINEAR)
        base = min((hexc(c) for c in f.cols), key=lambda c: c.sum())
        layer = Image.new("RGBA", P.col.size, tuple(int(v) for v in base) + (255,)); layer.putalpha(m)
        P.col = Image.alpha_composite(P.col, layer); P.dc = ImageDraw.Draw(P.col)
    # ground: long broad strokes, all over; mid: the body of the painting; accents: small, bright
    for level, spacing, (l0, l1), (w0, w1) in ((0, 3.4, (16, 32), (2.2, 3.4)), (1, 2.5, (10, 20), (1.1, 1.8)), (2, 4.5, (6, 12), (0.5, 0.9))):
        for p in seeds(mask, spacing, box, keep=1.0 if level < 2 else 0.35):
            col, fig = colour_at(p, level)
            c = field.trace(p, RNG.uniform(l0, l1) * (0.6 if fig is not None else 1.0))
            mem = member(c)
            cut = np.nonzero(mem != mem[0])[0]   # a stroke stays in the figure (or the ground) it starts in
            if len(cut): c = c[:max(cut[0], 3)]
            hot = heat(p[0])
            glow = None; gold = False
            if fig is not None:
                gold = RNG.random() < fig.gold and level >= 1
                if fig.glow and level >= 1: glow = col * fig.glow * (0.6 + 0.4 * RNG.random())
            else:
                if level == 2 and hot > 0.05 and RNG.random() < 0.6 * hot: glow = col * hot
                if level == 2 and p[0] < -150 and RNG.random() < 0.25: gold = True  # the orchard's leaf
            P.stroke(c, RNG.uniform(w0, w1) * (0.65 if fig is not None else 1.0), col, gold=gold, glow=glow, kind="comma" if level else "lens")
    # ember threads: they leave the bird and drift back through everything, cooling as they go
    for p in filaments_from:
        c = field.trace(p, RNG.uniform(60, 260), step=0.5)
        on = cells(box, mask, c)
        for r in np.split(np.arange(len(c)), np.where(np.diff(on.astype(int)) != 0)[0] + 1):
            if len(r) < 6 or not on[r[0]]: continue
            seg = c[r]
            h_ = max(0.15, heat(seg[len(seg) // 2][0]) ** 0.5)
            fig_here = np.zeros(len(seg), bool)
            for f in figures:
                fig_here |= cells(box, f.mask, seg) > 0.3
            for part in np.split(np.arange(len(seg)), np.where(np.diff(fig_here.astype(int)) != 0)[0] + 1):
                if len(part) < 6 or fig_here[part[0]]: continue
                warm = max(h_, 0.3)  # they keep some heat all the way to the butt
                P.stroke(seg[part], RNG.uniform(0.12, 0.22), hexc("#6a1e10") * (0.8 + 0.6 * h_), glow=hexc("#ffa040") * warm, kind="taper")
                P.glow_only(seg[part], 0.8, hexc("#ff7a28") * warm * 0.7)
    # sparks
    for p in seeds(mask, 6.0, box, keep=0.5):
        h_ = heat(p[0])
        if RNG.random() < 0.25 + 0.75 * h_:
            r = RNG.uniform(0.2, 0.5); col = hexc(("#ffd27a", "#ff8a36")[RNG.integers(2)])
            P.stroke(np.array([p, (p[0] - 0.6, p[1] + 0.2), (p[0] - 1.2, p[1])]), r, col, glow=col * (0.3 + 0.7 * h_), kind="lens")
    return P


def side():
    box = SIDE
    mask = material_mask(box)
    # the grey wolf with Ivan, out of the smoke on the forend; the wolf's hind end dissolves into it
    wolf_t = "translate(160,-61) scale(0.7)"
    s = A.Scene(); A.wolf(s.group(wolf_t)); A.ivan(s.group(wolf_t))
    lines = [(l, e) for l, e in s.items if 'fill="none"' in e or 'stroke=' in e]
    ivan_m = shape(A.ivan_shape, wolf_t, box)
    wolf_m = np.clip(shape(A.wolf_shape, wolf_t, box) - ivan_m, 0, 1)
    xs = np.arange(wolf_m.shape[1]) / FP + box[0]
    wolf_m *= np.clip((xs - 166) / 22, 0, 1)[None, :]
    raven_m = shape(A.raven_shape, "translate(108,-6) scale(0.62) rotate(13)", box)   # over the magazine
    tree_m = shape(A.tree_shape, "translate(-306,0)", box)                            # at the butt
    apple_m = shape(A.apples_shape, "translate(-306,0)", box)
    figures = [Figure(wolf_m, ["#b9bcc0", "#c9ccd2", "#9aa1ab", "#d8dadf", "#8d939b"], gold=0.0, halo=-0.6),
               Figure(ivan_m, ["#b8301e", "#d0452a", "#e6dcc6", "#8a2216"], gold=0.15, halo=-0.4),
               Figure(raven_m, ["#0b0a0c", "#121018", "#1c2030"], gold=0.0, halo=0.5),
               Figure(tree_m, ["#1c120a", "#2a1a10", "#3b2a1c"], gold=0.1, halo=0.35),
               Figure(apple_m, ["#d4a54e", "#e7c070", "#f5d98a"], gold=1.0, glow=0.35, halo=-0.5)]
    field = Field(box, [wolf_m, ivan_m, raven_m, tree_m, apple_m], seed=5)
    starts = [(RNG.uniform(300, 318), RNG.uniform(-70, -30)) for _ in range(170)] + \
             [(RNG.uniform(-60, 300), RNG.uniform(-80, 110)) for _ in range(110)]
    P = paint_canvas(box, mask, figures, field, starts)
    P.outline(lines)   # the wolf and Ivan keep their own engraved lines
    P.save("side")


def can():
    box = CAN
    mask = np.ones((int(box[3] * FP), int(box[2] * FP)), bool)
    s = A.Scene(); A.firebird(s.group("translate(372,6) scale(1.42,1.18)"))
    bird_m = svg_mask([(l, e) for l, e in s.items if l == "glow"], box)
    figures = [Figure(bird_m, ["#ffd27a", "#f6c453", "#fff1c2", "#ffe0a0", "#f08a2c"], glow=0.9, gold=0.25, halo=-0.6)]
    field = Field(box, [bird_m], seed=6)
    starts = [(RNG.uniform(430, 480), RNG.uniform(-6, 18)) for _ in range(130)]
    P = paint_canvas(box, mask, figures, field, starts)
    P.outline([(l, e) for l, e in s.items if l == "gold" or 'fill="#0b0d12"' in e])   # its eye, beak, crest
    P.save("can")


if __name__ == "__main__":
    side(); can()   # one random stream through both, in this order
