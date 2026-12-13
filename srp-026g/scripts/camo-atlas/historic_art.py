#!/usr/bin/env python3
"""Draw the historic ornament tiles (768 x 768 WebP): our own drawings of ancient styles.

python3 historic_art.py [--out DIR] [--only SLUG...]   (default: historic/'s catalogued tiles)
Pillow, NumPy and SciPy, and motifs_art.py beside this script for its pen and finish. No input
files: every shape and colour comes from this file and its seeds. Each style is drawn from what
the finds look like (see historic/SOURCES.txt), not traced from any picture. Written 2026-12-06;
with NumPy 2.4.4, SciPy 1.17.1 and Pillow 13.0.0 it reproduces the tiles byte for byte.

TILES holds 28 drawings shown to the owner on 2026-12-06; only those in historic/catalog.tsv are
items (Korchak Clay, 3221). The others stay here, unbuilt, for later picks (--only draws them).

As in motifs_art.py, every tile is drawn at twice its size with wrapped copies, so it repeats
with no seam. One tile is 12 cm of a gun (camo_scale 4.0), so the lines are kept bold (a stroke is
1.5 to 5 mm) and the figures a quarter to a half of the tile. Carved and stamped styles (stone,
wood, metal) carry a low relief drawn in; painted ones are flat.
"""
import argparse
import csv
import math
import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw
from scipy.ndimage import gaussian_filter

sys.path.insert(0, str(Path(__file__).resolve().parent))
import motifs_art as M  # noqa: E402
from motifs_art import W, SS, S, rgb, chaikin, place  # noqa: E402

YY, XX = (np.mgrid[:S, :S].astype(np.float64) + .5) / SS     # tile pixels, 0..768


# --- tools -----------------------------------------------------------------------------------
def col(h):
    return np.array(list(bytes.fromhex(h)), dtype=np.float64)


def soft(d):
    """Coverage from a signed distance in tile pixels (negative inside), one sample of blur."""
    return np.clip(.5 - d * SS, 0, 1)


def wrapd(a, period):
    """Distance from a to the nearest multiple of period."""
    return np.abs((a / period + .5) % 1 - .5) * period


def tri(t):
    """Triangle wave: 0 at whole numbers, 1 at halves."""
    return 1 - 2 * np.abs((t % 1) - .5)


def noise(rng, k, ky=None):
    return M.field(rng, k, ky, size=S)


def blend_ground(rng, dark, light, scales=((3, .6), (7, .3), (17, .15)), contrast=1.0):
    n = sum(w * noise(rng, k) for k, w in scales)
    t = np.clip(.5 + .5 * contrast * n / max(1e-9, sum(w for _, w in scales)) * 2, 0, 1)[..., None]
    return col(dark) * (1 - t) + col(light) * t


def level_ground(rng, hexes, scales=((3, .62), (5, .30), (11, .12)), cuts=(-.18, .22)):
    n = sum(w * noise(rng, k) for k, w in scales)
    return np.array([col(h) for h in hexes.split()])[np.digitize(n, cuts)]


class Mask(M.Pen):
    """A coverage mask drawn with the wrapped pen: fill 255 draws, 0 erases."""

    def __init__(self):
        self.image = Image.new('L', (S, S), 0)
        self.draw = ImageDraw.Draw(self.image)

    def line(self, points, width, fill):
        # The pen picks wrapped copies by the points alone; a thick stroke needs its width too.
        p = np.asarray(points, dtype=np.float64) * SS
        pad = width * SS / 2 + 2
        lo, hi = p.min(axis=0) - pad, p.max(axis=0) + pad
        for i in range(math.ceil(-hi[0] / S), math.floor((S - lo[0]) / S) + 1):
            for j in range(math.ceil(-hi[1] / S), math.floor((S - lo[1]) / S) + 1):
                self.draw.line([tuple(v) for v in p + [i * S, j * S]], fill=fill,
                               width=max(1, round(width * SS)), joint='curve')

    def ellipse(self, x, y, rx, ry, angle=0.0, fill=255, n=36):
        a = np.linspace(0, 2 * math.pi, n, endpoint=False)
        p = np.stack([rx * np.cos(a), ry * np.sin(a)], 1)
        c, s = math.cos(angle), math.sin(angle)
        self.polygon(p @ np.array([[c, s], [-s, c]]) + [x, y], fill)

    def get(self):
        return np.asarray(self.image, dtype=np.float64) / 255


class Canvas:
    def __init__(self, base):
        self.px = np.broadcast_to(np.asarray(base, dtype=np.float64), (S, S, 3)).copy()

    def paint(self, mask, colour, alpha=1.0):
        m = (mask * alpha)[..., None]
        self.px = self.px * (1 - m) + np.asarray(colour, dtype=np.float64) * m

    def relief(self, height, strength=.5, blur=2.0, light=(-.7, -.7)):
        """Light from the upper left on a height field (1 raised, -1 cut in)."""
        h = gaussian_filter(height, blur * SS, mode='wrap')
        gx = (np.roll(h, -1, 1) - np.roll(h, 1, 1)) * SS / 2
        gy = (np.roll(h, -1, 0) - np.roll(h, 1, 0)) * SS / 2
        shade = np.clip(-(gx * light[0] + gy * light[1]) * strength * 6, -.6, .6)
        self.px *= (1 + shade)[..., None]

    def tone(self, amount):
        self.px *= (1 + amount)[..., None]

    def done(self):
        return M.reduce(np.clip(self.px, 0, 255).astype(np.uint8))


def bezier(p0, p1, p2, p3, n=40):
    t = np.linspace(0, 1, n)[:, None]
    p0, p1, p2, p3 = map(np.asarray, (p0, p1, p2, p3))
    return (1 - t) ** 3 * p0 + 3 * (1 - t) ** 2 * t * p1 + 3 * (1 - t) * t * t * p2 + t ** 3 * p3


def lattice(cols, rows, half_drop=True):
    for c in range(cols):
        for r in range(rows):
            yield (c + .5) * W / cols, ((r + .5 + (.5 * (c % 2) if half_drop else 0)) * W / rows) % W


def bundle(pen, points, widths):
    """Parallel incised lines: strokes of falling width, alternately drawn and erased."""
    for k, w in enumerate(widths):
        pen.line(points, w, 255 if k % 2 == 0 else 0)


def warp(rng, amount, k=9):
    return XX + amount * noise(rng, k), YY + amount * noise(rng, k)


# --- Mezyn (Upper Palaeolithic, c. 18,000-15,000 BP): incised mammoth ivory -----------------
def square_meander(y0, height, period, x_phase=0.0):
    pts = []
    yt, yb = y0 + height * .2, y0 + height * .8
    for k in range(-1, int(W / period * 2) + 3):
        x = x_phase + k * period / 2
        a, b = (yb, yt) if k % 2 == 0 else (yt, yb)
        pts += [(x, a), (x, b)]
    return pts


def mezyn_meander(rng):
    ivory = blend_ground(rng, 'A39375', 'C6B897', contrast=1.3)
    cv = Canvas(ivory)
    ink = col('3B3125')
    lines = Mask()
    widths = (66, 46, 26, 8)
    # Three zones as on the Mezyn bracelet: square meanders, a zigzag zone and meanders again.
    zone = Mask()
    for y0, phase in ((0, 0), (512, 128)):
        bundle(lines, square_meander(y0 + 4, 248, 256, phase), widths)
    zig = Mask()
    pts = [(x, 300 + (0 if k % 2 == 0 else 168)) for k, x in enumerate(range(-128, W + 129, 96))]
    bundle(zig, pts, widths)
    zone.polygon([(-2, 268), (W + 2, 268), (W + 2, 500), (-2, 500)], 255)
    mz = zone.get()
    m = np.maximum(lines.get() * (1 - mz), zig.get() * mz)
    # Zone borders: a double line.
    for y in (0, 256, 512):
        border = soft(np.minimum(np.abs(wrapd(YY - y - 8, W) - 0), np.abs(wrapd(YY - y + 8, W))) - 4.5)
        m = np.maximum(m, border)
    cv.paint(m, ink, .92)
    cv.relief(-m, .35, 1.2)
    cv.tone(.06 * noise(rng, 5))
    return cv.done()


def chevron_field(cx, cy, horizontal, spacing, width):
    if horizontal:
        t = (wrapd(YY - cy, 384) + XX) / math.sqrt(2)
    else:
        t = (wrapd(XX - cx, 384) + YY) / math.sqrt(2)
    return soft(wrapd(t, spacing) - width / 2)


def mezyn_chevron(rng):
    ground = blend_ground(rng, '3A3027', '4E4134', contrast=1.4)
    cv = Canvas(ground)
    ochre, red = col('A87A43'), col('8C4B30')
    panel_x = (XX // 384) % 2
    panel_y = (YY // 384) % 2
    checker = (panel_x + panel_y) % 2
    a = chevron_field(0, 192, True, 44, 15)
    b = chevron_field(192, 0, False, 44, 15)
    m = np.where(checker == 0, a, b)
    # Panel frames: a double line round each panel.
    fx = np.minimum(wrapd(XX - 384, 384), 99)
    fy = np.minimum(wrapd(YY - 384, 384), 99)
    edge = np.minimum(fx, fy)
    frame = np.maximum(soft(np.abs(edge - 5) - 5), soft(np.abs(edge - 27) - 5))
    m = np.where(edge < 36, 0, m)
    colour = np.where((checker == 1)[..., None], red, ochre)
    cv.px = cv.px * (1 - m[..., None]) + colour * m[..., None]
    cv.paint(frame, ochre)
    cv.relief(-(m + frame), .3, 1.2)
    return cv.done()


# --- Mezhyrich (Upper Palaeolithic, c. 15,000 BP): red ochre painted on mammoth bone -----------
def mezhyrich_ochre(rng):
    bone = blend_ground(rng, '9E9277', 'BEB295', contrast=1.4)
    cv = Canvas(bone)
    ochre = col('8B3A22')
    x, y = warp(rng, 6)
    m = np.zeros((S, S))
    # Zone 1: a broad zigzag with a thin one beside it.
    for y0, amp, width in ((128, 70, 30), (224, 26, 12)):
        yc = y0 + amp * (2 * tri(x / 128) - 1)
        m = np.maximum(m, soft(np.abs(y - yc) * .88 - width / 2))
    # Zone 2: two rows of thumb-dabbed dots.
    for y0, off in ((322, 0), (386, 32)):
        dx = wrapd(x - off, 64)
        dy = y - y0
        m = np.maximum(m, soft(np.hypot(dx, dy) - 15))
    # Zone 3: hanging strokes ("fir" chevrons) under a line.
    m = np.maximum(m, soft(np.abs(y - 460) - 9))
    t = ((y - 470) * .55 + np.abs(wrapd(x - 48, 96)))
    branch = soft(wrapd(t, 34) - 7) * (y > 470) * (y < 620)
    stem = soft(np.abs(wrapd(x - 48, 96)) - 6) * (y > 460) * (y < 640)
    m = np.maximum(m, np.maximum(branch, stem))
    m = np.maximum(m, soft(np.abs(y - 680) - 22))      # a wide wash band
    brush = np.clip(.72 + .35 * noise(rng, 41) + .2 * noise(rng, 13), 0, 1)
    cv.paint(m, ochre, brush * .95)
    cv.tone(.05 * noise(rng, 4))
    return cv.done()


# --- Kamyana Mohyla (Stone Grave, Melitopol; Palaeolithic to Bronze Age): pecked figures -------
def animal(pen, kind, x, y, s, mirror=False):
    def P(pts):
        return place(pts, x, y, s, 0, mirror)
    if kind == 'bull':
        body = chaikin([(-.5, -.1), (-.2, -.2), (.25, -.24), (.38, -.16), (.5, -.12), (.56, -.02),
                        (.48, .02), (.36, 0), (.3, .12), (-.4, .1), (-.52, .02)], 2)
        pen.polygon(P(body), 255)
        for lx in (-.42, -.3, .2, .3):
            pen.line(P([(lx, .05), (lx + .02, .38)]), .07 * s, 255)
        pen.line(P(chaikin([(.4, -.16), (.36, -.32), (.46, -.42), (.58, -.4)], 2, False)), .045 * s, 255)
        pen.line(P(chaikin([(-.5, -.06), (-.6, .1), (-.58, .3)], 2, False)), .03 * s, 255)
    elif kind == 'deer':
        body = chaikin([(-.42, -.06), (-.1, -.12), (.25, -.12), (.32, -.2), (.38, -.42), (.5, -.46),
                        (.52, -.4), (.43, -.36), (.36, -.06), (.3, .06), (-.38, .08), (-.46, .0)], 2)
        pen.polygon(P(body), 255)
        for lx in (-.36, -.26, .18, .27):
            pen.line(P([(lx, .04), (lx, .42)]), .05 * s, 255)
        beam = [(.42, -.46), (.32, -.66), (.18, -.78)]
        pen.line(P(beam), .035 * s, 255)
        for t in ((.4, -.5, .5, -.66), (.35, -.62, .42, -.8), (.26, -.71, .28, -.86)):
            pen.line(P([t[:2], t[2:]]), .03 * s, 255)
    elif kind == 'horse':
        body = chaikin([(-.45, -.08), (-.1, -.14), (.22, -.12), (.4, -.36), (.56, -.36), (.6, -.3),
                        (.46, -.24), (.38, -.04), (.3, .08), (-.4, .08), (-.48, 0)], 2)
        pen.polygon(P(body), 255)
        for lx in (-.38, -.28, .16, .26):
            pen.line(P([(lx, .04), (lx - .03, .4)]), .05 * s, 255)
        pen.line(P(chaikin([(-.45, -.05), (-.6, .05), (-.62, .3)], 2, False)), .05 * s, 255)
    elif kind == 'fish':
        body = chaikin([(-.4, 0), (-.1, -.14), (.25, -.1), (.42, 0), (.25, .1), (-.1, .14)], 2)
        pen.polygon(P(body), 255)
        pen.polygon(P([(-.36, 0), (-.56, -.14), (-.52, 0), (-.56, .14)]), 255)


def stone_grave(rng):
    stone = blend_ground(rng, '675A47', '857560', contrast=1.5)
    cv = Canvas(stone)
    lichen = Mask()
    for _ in range(140):
        lichen.ellipse(rng.uniform(0, W), rng.uniform(0, W), rng.uniform(3, 9), rng.uniform(3, 8), rng.uniform(0, 3))
    figures = Mask()
    animal(figures, 'bull', 210, 200, 300)
    animal(figures, 'deer', 590, 330, 260, True)
    animal(figures, 'horse', 250, 560, 270, True)
    animal(figures, 'fish', 600, 640, 200)
    animal(figures, 'fish', 600, 90, 150, True)
    f = figures.get()
    # Pecked: the surface struck away in dots, lighter and rough.
    peck = (noise(rng, 190) + .6 * noise(rng, 97)) > -.35
    cups = Mask()
    for x, y in ((440, 120), (470, 160), (90, 380), (420, 470), (700, 470), (120, 720), (450, 700)):
        cups.circle(x, y, rng.uniform(13, 19), 255)
    c = cups.get()
    cv.paint(f * peck, col('C2B393'))
    cv.paint(f * (1 - peck), col('A89A7C'))
    cv.relief(-.5 * f, .25, 1.5)
    cv.paint(c, col('5D5143'))
    cv.relief(-c, .6, 2.5)
    cv.paint(lichen.get(), col('6E7158'), .45)
    cv.tone(.07 * noise(rng, 6) + .04 * noise(rng, 60))
    return cv.done()


# --- Cucuteni-Trypillia (c. 4800-3000 BC): painted pottery ------------------------------------
def spiral(cx, cy, r0, r1, turns, end_angle, sense=1, n=120):
    theta = np.linspace(0, turns * 2 * math.pi, n)
    r = r0 + (r1 - r0) * theta / theta[-1]
    a = end_angle - sense * (theta[-1] - theta)
    return np.stack([cx + r * np.cos(a), cy + r * np.sin(a)], 1)


def s_spiral(cx, cy, d, rise, R):
    """Two coils joined in an S: the left ends at its top heading right, the right at its bottom."""
    a = spiral(cx - d, cy + rise, 14, R, 1.25, -math.pi / 2)
    b = spiral(cx + d, cy - rise, 14, R, 1.25, math.pi / 2)
    link = bezier(a[-1], a[-1] + [R * 1.2, 0], b[-1] - [R * 1.2, 0], b[-1])
    return np.vstack([a, link[1:-1], b[::-1]]), (a[0], b[0])


def trypillia_spiral(rng, ground_hex='8E4631 9A4F37 A3583E', band='DCCDAE', ink='241C18'):
    cv = Canvas(level_ground(rng, ground_hex))
    outer, inner, dots = Mask(), Mask(), Mask()
    for cx, cy in ((384, 192), (0, 576)):
        path, eyes = s_spiral(cx, cy, 150, 34, 104)
        outer.line(path, 54, 255)
        inner.line(path, 32, 255)
        for e in eyes:
            dots.circle(*e, 20, 255)
    for cx, cy in ((0, 192), (384, 576)):          # the lens between the S figures
        outer.ellipse(cx, cy, 82, 40)
        inner.ellipse(cx, cy, 64, 23)
        dots.circle(cx, cy, 13, 255)
    for cx, cy in ((192, 384), (576, 384), (192, 0), (576, 0)):
        dots.circle(cx, cy, 15, 255)
    cv.paint(outer.get(), col(ink))
    cv.paint(inner.get(), col(band))
    cv.paint(dots.get(), col(ink))
    return cv.done()


def trypillia_earth(rng):
    return trypillia_spiral(rng, '5E5A40 66614A 6E6850', 'AE9F76', '2A2720')


def trypillia_wave(rng):
    cv = Canvas(level_ground(rng, 'A0714A AA7A51 B3845A'))
    ink, red = col('2A221E'), col('7D3424')
    for k, y0 in enumerate((128, 384, 640)):
        phase = 96 * k
        yc = y0 + 62 * np.sin(2 * math.pi * (XX - phase) / 384)
        slope = 62 * 2 * math.pi / 384 * np.cos(2 * math.pi * (XX - phase) / 384)
        d = (YY - yc) / np.sqrt(1 + slope ** 2)
        d = (d + W / 2) % W - W / 2
        cv.paint(soft(np.abs(d) - 22), red if k % 2 else ink)
        for off in (36, 54, 72, 90):
            cv.paint(soft(np.abs(np.abs(d) - off) - 3.6), ink)
    return cv.done()


def cucuteni_eyes(rng):
    cv = Canvas(level_ground(rng, '6E3324 7A3826 834029'))
    white, ink = col('D6C6A5'), col('211A17')
    o, i = Mask(), Mask()
    centres = [(192, 192), (576, 576)]
    for cx, cy in centres:
        for dx, dy in ((384, 384), (384, -384)):
            o.line([(cx - dx, cy - dy), (cx + dx, cy + dy)], 60, 255)
            i.line([(cx - dx, cy - dy), (cx + dx, cy + dy)], 36, 255)
    cv.paint(o.get(), ink)
    cv.paint(i.get(), white)
    for cx, cy in centres:
        for r, c in ((120, ink), (100, white), (78, col('7A3826')), (60, ink), (36, white), (17, ink)):
            m = Mask()
            m.circle(cx, cy, r, 255)
            cv.paint(m.get(), c)
    for cx, cy in ((576, 192), (192, 576)):
        for rx, ry, c in ((118, 52, ink), (98, 36, white), (78, 20, col('7A3826')), (30, 14, ink)):
            m = Mask()
            m.ellipse(cx, cy, rx, ry)
            cv.paint(m.get(), c)
    return cv.done()


# --- Corded Ware (c. 2900-2350 BC) ---------------------------------------------------------------
def corded_ware(rng):
    clay = blend_ground(rng, '76634F', '9A856C', contrast=1.4)
    cv = Canvas(clay)
    cut = Mask()
    for z in range(3):
        y0 = z * 256
        for row in range(3):
            y = y0 + 34 + row * 34
            for k in range(48):
                cut.ellipse(k * 16 + (8 if row % 2 else 0), y, 12, 5.5, -.55)
        # Hanging triangles filled with hatching, under a line.
        cut.line([(-10, y0 + 148), (W + 10, y0 + 148)], 7, 255)
        hatch = Mask()
        tri_m = Mask()
        for k in range(6):
            x = k * 128 + (64 if z % 2 else 0)
            tri_m.polygon([(x - 56, y0 + 156), (x + 56, y0 + 156), (x, y0 + 244)], 255)
            cut.line([(x - 56, y0 + 156), (x, y0 + 244), (x + 56, y0 + 156)], 7, 255)
        lines = soft(wrapd(XX - YY, 24) / math.sqrt(2) - 3.2)
        m = np.maximum(cut.get(), tri_m.get() * lines)
        cut.image = Image.fromarray((m * 255).astype(np.uint8))
        cut.draw = ImageDraw.Draw(cut.image)
    m = cut.get()
    cv.paint(m, col('4A3D31'), .85)
    cv.relief(-m, .45, 1.1)
    cv.tone(.08 * noise(rng, 4))
    return cv.done()


# --- Funnel Beaker (c. 4300-2800 BC): white-filled incisions on dark burnished ware -----------
def funnel_beaker(rng):
    dark = blend_ground(rng, '2A2723', '3A3530', contrast=1.2)
    cv = Canvas(dark)
    m = np.zeros((S, S))
    band = (YY % 384) > 96            # vertical stroke columns; a horizontal band between them
    colx = XX % 128
    ladder = (np.abs(colx - 32) < 22) & (wrapd(YY, 24) < 6)
    zx = 96 + 16 * (2 * tri(YY / 48) - 1)
    zig = soft(np.abs(XX % 128 - zx) * .8 - 6)
    m = np.maximum(m, np.where(band, np.maximum(ladder.astype(float), zig), 0))
    yb = YY % 384
    top = yb <= 96
    tri_m = Mask()
    for k in range(8):
        for y0 in (0, 384):
            x = k * 96
            tri_m.polygon([(x, y0 + 14), (x + 96, y0 + 14), (x + 48, y0 + 82)], 255)
            tri_m.polygon([(x + 16, y0 + 24), (x + 80, y0 + 24), (x + 48, y0 + 66)], 0)
    m = np.maximum(m, tri_m.get() * top)
    stab = soft(np.hypot(wrapd(XX - 48, 32), yb - 90) - 5) + soft(np.hypot(wrapd(XX - 32, 32), wrapd(YY - 6, 384)) - 5)
    m = np.maximum(m, np.clip(stab, 0, 1))
    cv.paint(m, col('B4AA90'), .9)
    cv.tone(.06 * noise(rng, 5) + .05 * noise(rng, 2))
    return cv.done()


# --- Scythian animal style (7th-4th c. BC) ------------------------------------------------------
STAG_BODY = chaikin([(-.5, -.02), (-.36, -.13), (-.05, -.15), (.15, -.15), (.24, -.22), (.31, -.32),
                     (.38, -.34), (.46, -.32), (.6, -.24), (.59, -.2), (.47, -.19), (.36, -.16), (.28, -.02),
                     (.22, .07), (0, .1), (-.3, .1), (-.46, .07), (-.53, .02)], 2)
# Legs folded under the body, hooves pointing forward, as on the Kostromskaya stag.
STAG_LEGS = (chaikin([(.14, .0), (.26, .04), (.24, .12), (.36, .15), (.38, .19), (.12, .2), (.06, .12)], 1),
             chaikin([(-.36, .0), (-.22, .04), (-.24, .12), (-.1, .15), (-.08, .19), (-.36, .2), (-.42, .1)], 1))


def stag(pen, x, y, s, mirror, fill=255):
    P = lambda pts: place(pts, x, y, s, 0, mirror)
    pen.polygon(P(STAG_BODY), fill)
    for leg in STAG_LEGS:
        pen.polygon(P(leg), fill)
    pen.polygon(P([(.36, -.31), (.25, -.4), (.4, -.34)]), fill)               # ear
    # The antlers lie back along the body: a beam from the head to the rump, its tines a row
    # of S-curls standing on it like a crest.
    beam = chaikin([(.36, -.33), (.26, -.3), (.05, -.25), (-.22, -.22), (-.44, -.14)], 2, False)
    pen.line(P(beam), .05 * s, fill)
    for t in np.linspace(.2, .94, 6):
        bx, by = beam[int(t * (len(beam) - 1))]
        curl = spiral(0, 0, .016, .07, 1.05, math.pi * .5, 1, 36)
        tine = np.vstack([[(bx, by), (bx + .01, by - .07)], curl[::-1] + [bx - .06, by - .12]])
        pen.line(P(tine), .036 * s, fill)


def stag_details(pen, x, y, s, mirror):
    P = lambda pts: place(pts, x, y, s, 0, mirror)
    pen.circle(*P([(.43, -.28)])[0], .02 * s, 255)
    pen.line(P(spiral(-.33, -.01, .01, .07, .9, -.5, 1, 30)), .018 * s, 255)    # haunch comma
    pen.line(P(spiral(.14, -.03, .01, .06, .9, -2.5, -1, 30)), .018 * s, 255)  # shoulder comma


def scythian_stag(rng, ground='1F1C19 23201C 272320', gold='B38D41', ink='1C1915'):
    cv = Canvas(level_ground(rng, ground))
    body, detail = Mask(), Mask()
    for r in range(3):
        for c in range(2):
            x = c * 384 + 192 + (192 if r % 2 else 0)
            y = r * 256 + 160
            body_mirror = r % 2 == 1
            stag(body, x, y, 330, body_mirror)
            stag_details(detail, x, y, 330, body_mirror)
    b = body.get()
    cv.paint(b, col(gold))
    cv.paint(detail.get(), col(ink), .8)
    cv.relief(b - .6 * detail.get(), .55, 1.8)
    cv.tone(.08 * noise(rng, 30) * b)
    return cv.done()


def scythian_bronze(rng):
    return scythian_stag(rng, '3A3D2C 3F4230 444734', '8A6A3E', '2B2A1F')


def plaque(pen, kind, x, y, r, angle):
    if kind == 0:                                        # rosette
        pen.circle(x, y, r, 255)
        pen.circle(x, y, r * .8, 0)
        for k in range(8):
            a = angle + k * math.pi / 4
            pen.ellipse(x + .5 * r * math.cos(a), y + .5 * r * math.sin(a), .26 * r, .13 * r, a)
        pen.circle(x, y, .22 * r, 255)
    elif kind == 1:                                      # lozenge with a boss
        pts = place([(0, -1), (.75, 0), (0, 1), (-.75, 0)], x, y, r, angle)
        pen.polygon(pts, 255)
        pen.polygon(place([(0, -.7), (.5, 0), (0, .7), (-.5, 0)], x, y, r, angle), 0)
        pen.circle(x, y, .28 * r, 255)
    elif kind == 2:                                      # beaded ring
        for k in range(12):
            a = angle + k * math.pi / 6
            pen.circle(x + .8 * r * math.cos(a), y + .8 * r * math.sin(a), .16 * r, 255)
        pen.circle(x, y, .42 * r, 255)
    else:                                                # bird-head volute: two beaks back to back
        for m in (False, True):
            curl = spiral(0, 0, .08, .55, 1.1, -math.pi / 2, 1, 40)
            pen.line(place(curl, x, y, r, angle, m), .17 * r, 255)
            pen.polygon(place([(.08, -.62), (.5, -.75), (.25, -.45)], x, y, r, angle, m), 255)


def scythian_plaques(rng):
    cv = Canvas(blend_ground(rng, '2A1F1A', '3A2A22', contrast=1.2))
    pen = Mask()
    for i, (x, y) in enumerate(lattice(6, 6)):
        kind = (i + (i // 6)) % 4
        plaque(pen, kind, x, y, 48, rng.uniform(-.2, .2))
    m = pen.get()
    cv.paint(m, col('B08A3E'))
    cv.relief(m, .6, 1.6)
    return cv.done()


def rams_horn(pen, x, y, s, flip, fill=255):
    """The double ram's-horn volute of steppe felt: a stem splitting into two outward curls."""
    for m in (False, True):
        curl = spiral(0, 0, .04, .26, 1.15, math.pi * .5, -1, 60)
        pts = np.vstack([[(0, .45), (0, .12)], curl[::-1] + [.26, -.1]])
        pen.line(place(pts, x, y, s, math.pi if flip else 0, m), .1 * s, fill)


def rams_horn_felt(rng):
    red, ochre, ink = col('7A3526'), col('A9813E'), col('2A231F')
    cv = Canvas(red)
    # Counterchange: alternate squares change ground and figure.
    sq = ((XX // 192) + (YY // 192)) % 2
    cv.px = np.where(sq[..., None] == 1, ochre, red) + 0
    fig = Mask()
    for c in range(4):
        for r in range(4):
            rams_horn(fig, c * 192 + 96, r * 192 + 92, 210, (c + r) % 2 == 1)
    f = fig.get()
    figure = np.where(sq[..., None] == 1, red, ochre)
    cv.px = cv.px * (1 - f[..., None]) + figure * f[..., None]
    grid = soft(np.minimum(wrapd(XX, 192), wrapd(YY, 192)) - 5)
    cv.paint(grid, ink)
    cv.tone(.06 * noise(rng, 7) + .04 * noise(rng, 80))
    return cv.done()


# --- Zbruch idol (9th-10th c.): low relief in limestone -------------------------------------------
def figure(pen, x, y, h, kind):
    P = lambda pts, m=False: place(pts, x, y, h, 0, m)
    if kind in ('horn', 'ring'):
        pen.polygon(P(chaikin([(-.12, -.42), (-.1, -.62), (0, -.7), (.1, -.62), (.12, -.42)], 2)), 255)
        pen.ellipse(x, y - .36 * h, .12 * h, .11 * h)
        pen.polygon(P([(-.16, -.25), (.16, -.25), (.18, .48), (-.18, .48)]), 255)
        pen.line(P([(-.15, -.22), (-.24, .02), (.06, .06)]), .07 * h, 255)
        if kind == 'horn':
            pen.line(P([(.15, -.22), (.22, -.05), (.06, -.04)]), .07 * h, 255)
            pen.polygon(P(chaikin([(.02, -.06), (.08, -.04), (.02, .18), (-.04, .3), (-.06, .3), (-.02, .16)], 2)), 255)
        else:
            pen.line(P([(.15, -.22), (.24, .02), (.12, .06)]), .07 * h, 255)
            pen.circle(*P([(.12, .1)])[0], .07 * h, 255)
            pen.circle(*P([(.12, .1)])[0], .035 * h, 0)
    elif kind == 'dancer':
        pen.ellipse(x, y - .3 * h, .11 * h, .11 * h)
        pen.polygon(P([(-.13, -.18), (.13, -.18), (.15, .48), (-.15, .48)]), 255)
        pen.line(P([(-.5, -.12), (-.13, -.14)]), .07 * h, 255)
        pen.line(P([(.13, -.14), (.5, -.12)]), .07 * h, 255)
    elif kind == 'kneeler':
        pen.ellipse(x, y - .2 * h, .1 * h, .1 * h)
        pen.polygon(P([(-.14, -.1), (.14, -.1), (.16, .22), (-.16, .22)]), 255)
        pen.polygon(P([(-.16, .2), (.3, .2), (.32, .4), (-.16, .4)]), 255)
        pen.polygon(P([(-.18, .18), (-.06, .2), (-.12, .48), (-.26, .48)]), 255)
        for m in (False, True):
            pen.line(P([(.14, -.06), (.3, -.24), (.32, -.5)], m), .07 * h, 255)


def horse_relief(pen, x, y, s, mirror=False):
    P = lambda pts: place(pts, x, y, s, 0, mirror)
    body = chaikin([(-.42, -.06), (-.1, -.12), (.2, -.1), (.36, -.34), (.5, -.36), (.54, -.28),
                    (.42, -.22), (.34, -.02), (.28, .1), (-.38, .1), (-.46, .02)], 2)
    pen.polygon(P(body), 255)
    for lx in (-.36, -.24, .16, .26):
        pen.polygon(P([(lx - .035, .06), (lx + .035, .06), (lx + .03, .42), (lx - .03, .42)]), 255)
    pen.line(P(chaikin([(-.42, -.03), (-.54, .1), (-.52, .32)], 2, False)), .05 * s, 255)


def zbruch_idol(rng):
    stone = blend_ground(rng, '64625B', '7E7B71', contrast=1.6)
    cv = Canvas(stone)
    fig = Mask()
    figure(fig, 150, 170, 270, 'horn')
    figure(fig, 534, 170, 270, 'ring')
    horse_relief(fig, 348, 210, 170)
    horse_relief(fig, 730, 210, 170, True)
    for k in range(4):
        figure(fig, k * 192 + 96, 430, 180, 'dancer')
    figure(fig, 192, 645, 190, 'kneeler')
    figure(fig, 576, 645, 190, 'kneeler')
    f = fig.get()
    ridges = np.zeros((S, S))
    for y in (0, 330, 540):
        ridges = np.maximum(ridges, soft(np.abs(wrapd(YY - y, W)) - 11))
    h = np.maximum(f, ridges)
    cv.paint(h, col('A9A598'), .85)
    cv.relief(h, .8, 2.4)
    lichen = (noise(rng, 23) + .5 * noise(rng, 71)) > .55
    cv.paint(lichen.astype(float), col('7D8068'), .5)
    cv.tone(.06 * noise(rng, 90) + .05 * noise(rng, 9))
    return cv.done()


# --- Slavic temple rings (Radimichi seven-rayed, 10th c.) ---------------------------------------
def temple_ring(pen, x, y, s, angle):
    P = lambda pts: place(pts, x, y, s, angle)
    a = np.linspace(0, 2 * math.pi, 48)
    loop = np.stack([.2 * np.cos(a), -.26 + .2 * np.sin(a)], 1)
    pen.line(P(loop), .05 * s, 255)
    t = np.linspace(0, math.pi, 30)
    shield = np.vstack([np.stack([.34 * np.cos(t), -.06 + .34 * np.sin(t)], 1),
                        np.stack([.16 * np.cos(t[::-1]), -.06 + .16 * np.sin(t[::-1])], 1)])
    pen.polygon(P(shield), 255)
    for k in range(7):
        b = math.radians(12 + k * 26)
        base = np.array([math.cos(b), math.sin(b)])
        side = np.array([-base[1], base[0]])
        root = base * .32 + [0, -.06]
        tip = base * .62 + [0, -.06]
        pen.polygon(P([root + side * .045, tip, root - side * .045]), 255)
        pen.circle(*P([tip])[0], .05 * s, 255)


def temple_rings(rng):
    cv = Canvas(blend_ground(rng, '25272A', '33353A', contrast=1.3))
    beads = Mask()
    pen = Mask()
    for x, y in lattice(3, 3):
        temple_ring(pen, x + rng.uniform(-25, 25), y + rng.uniform(-25, 25), 250, rng.uniform(-.4, .4))
    for x, y in lattice(3, 3):
        beads.circle((x + 128) % W, (y + 96) % W, 15, 255)
    m = pen.get()
    cv.paint(beads.get(), col('5B6B6A'))
    cv.relief(beads.get(), .5, 1.5)
    cv.paint(m, col('A3A39C'))
    cv.relief(m, .7, 1.4)
    cv.tone(.1 * noise(rng, 40) * m)
    return cv.done()


# --- Slavic finger fibulae (Dnieper type, 6th-7th c.) -------------------------------------------
def fibula(pen, x, y, s, angle, fill=255):
    P = lambda pts: place(pts, x, y, s, angle)
    t = np.linspace(math.pi, 2 * math.pi, 30)
    head = np.stack([.27 * np.cos(t), -.24 + .27 * np.sin(t)], 1)
    pen.polygon(P(np.vstack([head, [(.27, -.22), (-.27, -.22)]])), fill)
    for k in range(7):
        b = math.pi + (k + .5) * math.pi / 7
        pen.circle(*P([(.29 * math.cos(b), -.24 + .29 * math.sin(b))])[0], .05 * s, fill)
    pen.polygon(P([(-.08, -.24), (.08, -.24), (.06, -.08), (-.06, -.08)]), fill)
    foot = chaikin([(0, -.1), (.13, -.06), (.2, .02), (.1, .08), (.17, .2), (.08, .34),
                    (.07, .4), (.11, .46), (0, .54), (-.11, .46), (-.07, .4), (-.08, .34), (-.17, .2),
                    (-.1, .08), (-.2, .02), (-.13, -.06)], 2)
    pen.polygon(P(foot), fill)


def fibula_lines(pen, x, y, s, angle):
    P = lambda pts: place(pts, x, y, s, angle)
    for r in (.19, .11):
        t = np.linspace(math.pi * 1.08, math.pi * 1.92, 24)
        pen.line(P(np.stack([r * np.cos(t), -.24 + r * np.sin(t)], 1)), .018 * s, 255)
    pen.line(P([(0, .0), (0, .34)]), .018 * s, 255)
    pen.line(P([(-.1, .2), (0, .1), (.1, .2)]), .016 * s, 255)
    pen.line(P([(-.07, .3), (0, .22), (.07, .3)]), .016 * s, 255)
    pen.circle(*P([(-.04, .46)])[0], .02 * s, 255)
    pen.circle(*P([(.04, .46)])[0], .02 * s, 255)


def finger_fibulae(rng):
    cv = Canvas(blend_ground(rng, '2F2820', '403629', contrast=1.3))
    body, lines = Mask(), Mask()
    for k, (x, y) in enumerate(lattice(3, 3)):
        a = (k * 2.1) % (2 * math.pi) + rng.uniform(-.3, .3)
        fibula(body, x, y, 215, a)
        fibula_lines(lines, x, y, 215, a)
    b = body.get()
    patina = np.clip(.45 + noise(rng, 11) * 1.6 + .5 * noise(rng, 37), 0, 1)[..., None]
    metal = col('8E6C3C') * (1 - patina) + col('617060') * patina
    cv.px = cv.px * (1 - b[..., None]) + metal * b[..., None]
    cv.paint(lines.get(), col('3A3125'), .7)
    cv.relief(b - .7 * lines.get(), .6, 1.6)
    return cv.done()


# --- Chernyakhiv culture (3rd-5th c.): grey wheel-made ware with burnished patterns -------------
def chernyakhiv_ware(rng):
    cv = Canvas(blend_ground(rng, '4A4844', '5C5954', contrast=1.2))
    x, y = warp(rng, 4)
    zone = (YY // 192) % 4
    lattice_m = np.maximum(soft(wrapd(x + y, 64) / math.sqrt(2) - 6), soft(wrapd(x - y, 64) / math.sqrt(2) - 6))
    yc = 96 + 46 * (2 * tri(x / 96) - 1)
    zig = np.maximum(soft(np.abs(YY % 192 - yc) * .7 - 6), soft(np.abs(YY % 192 - yc - 34) * .7 - 6))
    vert = soft(wrapd(x, 32) - 5)
    loops = soft(np.abs(np.hypot(wrapd(x, 96), YY % 192 - 192) - 120) - 7)
    pattern = np.choose(zone.astype(int), [lattice_m, zig, vert, loops])
    inside = np.clip(np.minimum(YY % 192, 192 - YY % 192) / 2 - 8, 0, 1)
    cv.paint(pattern * inside, col('77746C'), .8)
    ridges = soft(np.abs(wrapd(YY, 192)) - 7)
    cv.relief(ridges, .6, 2.0)
    cv.tone(.05 * noise(rng, 6))
    return cv.done()


# --- Prague-Korchak (6th-7th c.): hand-made pots, fire clouds and fingernail rows --------------
def korchak_clay(rng):
    cv = Canvas(level_ground(rng, '33291F 5B4231 7B5639 8E6844', ((2, .5), (4, .35), (9, .2)), (-.3, -.02, .25)))
    nails = Mask()
    for y0 in (90, 474):
        for row, dy in enumerate((0, 46)):
            for k in range(16):
                x = k * 48 + (24 if row else 0)
                a = np.linspace(-1.1, 1.1, 14)
                arc = np.stack([x + 17 * np.sin(a), y0 + dy - 9 * np.cos(a)], 1)
                nails.line(arc, 7, 255)
    m = nails.get()
    cv.paint(m, col('2A2018'), .6)
    cv.relief(-m, .7, 1.2)
    grit = (noise(rng, 230) > .78).astype(float)
    cv.paint(grit, col('A99A82'), .5)
    cv.tone(.06 * noise(rng, 33))
    return cv.done()


# --- Archaic geometric signs of embroidery (rhombus "sown field", Berehynia, Tree of Life) -----
def rhombus_uv(cx_period, cy_period, a, b, shift=(0, 0)):
    """u, v in a rhombus of half-diagonals a, b around the nearest centre of a rectangular lattice."""
    dx = (XX - shift[0] + cx_period / 2) % cx_period - cx_period / 2
    dy = (YY - shift[1] + cy_period / 2) % cy_period - cy_period / 2
    return dx / a + dy / b, dx / a - dy / b


def sown_field(rng, ground='CBBD9B', field_='8E2E22', ink='2A2320', dot='CBBD9B'):
    cv = Canvas(blend_ground(rng, ground, ground, contrast=0))
    u, v = rhombus_uv(256, 256, 120, 120)
    out = np.maximum(np.abs(u), np.abs(v))
    cv.paint(soft((out - 1) * 120 * .7), col(ink))
    cv.paint(soft((out - .86) * 120 * .7), col(field_))
    cross = np.minimum(np.abs(u), np.abs(v)) * 120 * .7
    cv.paint(soft(cross - 5) * (out < .9), col(ink))
    dots = np.hypot(np.abs(u) - .45, np.abs(v) - .45) * 120 * .7
    cv.paint(soft(dots - 10), col(dot))
    u2, v2 = rhombus_uv(256, 256, 54, 54, (128, 128))
    o2 = np.maximum(np.abs(u2), np.abs(v2))
    cv.paint(soft((o2 - 1) * 54 * .7), col(ink))
    cv.paint(soft((o2 - .55) * 54 * .7), col(field_))
    cv.paint(soft(np.hypot(u2, v2) * 54 * .7 - 7), col(dot))
    cv.tone(.04 * noise(rng, 5))
    return cv.done()


def sown_field_earth(rng):
    return sown_field(rng, '6A6748', '3D3427', '231F19', 'A0834D')


def endless_lozenge(rng):
    cv = Canvas(blend_ground(rng, '978666', 'AA9A77', contrast=1.0))
    u, v = rhombus_uv(192, 256, 96, 128)
    d = np.maximum(np.abs(u), np.abs(v))
    ring = np.floor(d * 4)
    bands = wrapd(d * 4, 1) * 96 / 4 * .7
    m = soft(bands - 5.5) * (d < 1.06)
    colour = np.where((ring % 2 == 0)[..., None], col('4A3B2B'), col('65653D'))
    cv.px = cv.px * (1 - m[..., None]) + colour * m[..., None]
    cv.paint(soft(np.hypot(u, v) * 96 * .7 - 8), col('4A3B2B'))
    cv.tone(.05 * noise(rng, 5))
    return cv.done()


def tree_of_life(pen, x, y, s):
    P = lambda pts, m=False: place(pts, x, y, s, 0, m)
    pen.polygon(P([(-.04, .5), (.04, .5), (.04, -.42), (-.04, -.42)]), 255)
    pen.polygon(P([(0, .32), (.22, .5), (-.22, .5)]), 255)                       # root mound
    pen.polygon(P([(0, -.62), (.1, -.47), (0, -.36), (-.1, -.47)]), 255)         # crown lozenge
    for m in (False, True):
        for k, (y0, reach) in enumerate(((.28, .36), (.06, .32), (-.16, .26))):
            br = chaikin([(0, y0), (reach * .5, y0 - .04), (reach * .85, y0 - .16), (reach, y0 - .3)], 2, False)
            pen.line(P(br, m), .045 * s, 255)
            tip = br[-1]
            pen.polygon(P([(tip[0], tip[1] - .09), (tip[0] + .06, tip[1]), (tip[0], tip[1] + .07), (tip[0] - .06, tip[1])], m), 255)
            if k < 2:
                pen.line(P([(reach * .5, y0 - .04), (reach * .45, y0 - .14)], m), .03 * s, 255)
        bird = chaikin([(.12, -.48), (.2, -.54), (.26, -.52), (.3, -.56), (.28, -.48), (.36, -.4), (.18, -.4)], 1)
        pen.polygon(P(bird, m), 255)


def tree_of_life_tile(rng):
    cv = Canvas(blend_ground(rng, '857B5B', '958A68', contrast=1.0))
    pen, fill = Mask(), Mask()
    for x, y in ((192, 192), (576, 576)):
        tree_of_life(pen, x, y, 330)
    for x, y in ((576, 192), (192, 576)):
        for r, f in ((70, 255), (52, 0), (30, 255)):
            fill.polygon([(x, y - r), (x + r * .8, y), (x, y + r), (x - r * .8, y)], f)
        for dx, dy in ((0, -100), (0, 100), (-95, 0), (95, 0)):
            fill.polygon([(x + dx, y + dy - 16), (x + dx + 13, y + dy), (x + dx, y + dy + 16), (x + dx - 13, y + dy)], 255)
    cv.paint(pen.get(), col('6B2B22'))
    cv.paint(fill.get(), col('2B2420'))
    cv.tone(.04 * noise(rng, 5))
    return cv.done()


def berehynia(pen, x, y, s):
    P = lambda pts, m=False: place(pts, x, y, s, 0, m)
    pen.polygon(P([(0, -.5), (.07, -.42), (0, -.34), (-.07, -.42)]), 255)
    pen.polygon(P([(0, -.32), (.14, -.12), (0, .06), (-.14, -.12)]), 255)
    pen.polygon(P([(0, .02), (.24, .4), (-.24, .4)]), 255)
    for m in (False, True):
        pen.line(P([(.08, -.22), (.26, -.2), (.3, -.42)], m), .05 * s, 255)
        pen.polygon(P([(.3, -.56), (.35, -.48), (.3, -.4), (.25, -.48)], m), 255)
        pen.line(P([(.08, .38), (.1, .52), (.18, .52)], m), .045 * s, 255)


def berehynia_tile(rng):
    cv = Canvas(blend_ground(rng, '4E3F2D', '5B4A35', contrast=1.0))
    pen, small = Mask(), Mask()
    for r in range(2):
        for c in range(3):
            berehynia(pen, c * 256 + 128 + (128 if r else 0), r * 384 + 190, 300)
    for r in range(2):
        for c in range(3):
            x, y = c * 256 + (128 if r else 0), r * 384 + 190
            small.polygon([(x, y - 46), (x + 34, y), (x, y + 46), (x - 34, y)], 255)
            small.polygon([(x, y - 26), (x + 18, y), (x, y + 26), (x - 18, y)], 0)
            small.circle(x, y, 8, 255)
    band = soft(np.abs(wrapd(YY - 384, 384)) - 6) + soft(np.abs(np.abs(wrapd(YY - 384, 384)) - 20) - 3)
    cv.paint(pen.get(), col('A88B55'))
    cv.paint(small.get(), col('7E3A27'))
    cv.paint(np.clip(band, 0, 1), col('2B241C'))
    cv.tone(.04 * noise(rng, 5))
    return cv.done()


def running_water(rng):
    cv = Canvas(blend_ground(rng, '363E3C', '444D4A', contrast=1.2))
    light, mid = col('7F8B85'), col('5D6A66')
    for k in range(4):
        y0 = k * 192 + 96
        if k % 2 == 0:
            yc = y0 + 26 * np.sin(2 * math.pi * (XX - 48 * k) / 192)
            slope = np.abs(26 * 2 * math.pi / 192 * np.cos(2 * math.pi * (XX - 48 * k) / 192))
        else:
            yc = y0 + 30 * (2 * tri((XX - 48 * k) / 128) - 1)
            slope = 4 * 30 / 128 + 0 * XX
        d = (YY - yc) / np.sqrt(1 + slope ** 2)
        for off, c in ((-34, mid), (0, light), (34, mid)):
            cv.paint(soft(np.abs(d - off) - 7.5), c)
    cv.tone(.05 * noise(rng, 5))
    return cv.done()


# --- Chip carving and birch bark ----------------------------------------------------------------
LIGHT = np.array([-.7, -.7])


def facet(pen_canvas, pts, inward, wood, depth=.42):
    """One facet of a chip: it slopes down towards `inward`, lit from the upper left."""
    inward = np.asarray(inward, dtype=np.float64)
    inward = inward / max(1e-9, np.linalg.norm(inward))
    shade = 1 + depth * float(inward @ LIGHT) * -1 - .12
    m = Mask()
    m.polygon(pts, 255)
    pen_canvas.paint(m.get(), wood * shade)


def chip_triangle(cv, a, b, c, wood):
    g = (np.asarray(a) + b + c) / 3
    for p, q in ((a, b), (b, c), (c, a)):
        mid = (np.asarray(p) + q) / 2
        facet(cv, [p, q, g], g - mid, wood)


def wood_ground(rng, dark, light):
    grain = noise(rng, 3, 40) * .7 + noise(rng, 7, 90) * .3
    t = np.clip(.5 + .8 * grain, 0, 1)[..., None]
    return col(dark) * (1 - t) + col(light) * t


def chip_rosettes(rng):
    cv = Canvas(wood_ground(rng, '9C7E58', 'B39570'))
    wood = col('A68862')
    for cx, cy, R in ((192, 192, 150), (576, 576, 150)):
        for k in range(6):
            a = k * math.pi / 3
            tip = np.array([cx + R * math.cos(a), cy + R * math.sin(a)])
            side = np.array([-math.sin(a), math.cos(a)])
            centre = np.array([cx, cy])
            t = np.linspace(0, 1, 16)[:, None]
            bulge = np.sin(t * math.pi) * R * .29
            axis = centre + (tip - centre) * t
            left = axis + side * bulge
            right = axis - side * bulge
            # An even pocket, not two lit facets: lit halves would make the flower seem to turn.
            outline = np.vstack([left, right[::-1]])
            for scale, tone in ((1.0, .78), (.62, .64)):
                m = Mask()
                m.polygon(centre + (tip - centre) * .5 + (outline - (centre + (tip - centre) * .5)) * scale, 255)
                cv.paint(m.get(), wood * tone)
        n = 24
        for k in range(n):
            a0, a1 = 2 * math.pi * k / n, 2 * math.pi * (k + 1) / n
            r0, r1 = R + 10, R + 52
            p0 = (cx + r0 * math.cos(a0), cy + r0 * math.sin(a0))
            p1 = (cx + r0 * math.cos(a1), cy + r0 * math.sin(a1))
            q = (cx + r1 * math.cos((a0 + a1) / 2), cy + r1 * math.sin((a0 + a1) / 2))
            chip_triangle(cv, p0, p1, q, wood)
    for cx, cy in ((576, 192), (192, 576)):              # a lozenge pocket: four facets to its centre
        c = np.array([cx, cy], dtype=np.float64)
        tips = [c + (0, -120), c + (80, 0), c + (0, 120), c + (-80, 0)]
        for k in range(4):
            p, q = tips[k], tips[(k + 1) % 4]
            facet(cv, [p, q, c], c - (p + q) / 2, wood)
    cv.tone(.05 * noise(rng, 4))
    return cv.done()


def chip_bands(rng):
    cv = Canvas(wood_ground(rng, '74583B', '8E6D4D'))
    wood = col('86664A')
    for y0 in (0, 384):
        for k in range(8):                                  # a zigzag band: teeth up and down
            x = k * 96
            chip_triangle(cv, (x + 4, y0 + 110), (x + 92, y0 + 110), (x + 48, y0 + 24), wood)
            chip_triangle(cv, (x + 52, y0 + 120), (x + 140, y0 + 120), (x + 96, y0 + 206), wood)
        for k in range(12):                                 # hourglass pairs
            x = k * 64
            yb = y0 + 290
            chip_triangle(cv, (x + 6, yb - 66), (x + 58, yb - 66), (x + 32, yb - 4), wood)
            chip_triangle(cv, (x + 6, yb + 66), (x + 58, yb + 66), (x + 32, yb + 4), wood)
    cv.tone(.05 * noise(rng, 4))
    return cv.done()


def birch_bark(rng):
    cv = Canvas(blend_ground(rng, '9A6E43', 'B2885A', ((2, .5), (5, .3), (13, .2)), 1.3))
    lent = Mask()
    for _ in range(170):
        x, y = rng.uniform(0, W, 2)
        L = rng.uniform(18, 80)
        lent.line([(x, y), (x + L, y + rng.uniform(-1, 1))], rng.uniform(3, 6), 255)
    emb = Mask()
    for y0 in (0, 384):
        for k in range(6):
            x = k * 128 + 64
            emb.polygon([(x, y0 + 40), (x + 64, y0 + 104), (x, y0 + 168), (x - 64, y0 + 104)], 255)
            emb.polygon([(x, y0 + 66), (x + 38, y0 + 104), (x, y0 + 142), (x - 38, y0 + 104)], 0)
            emb.circle(x, y0 + 104, 14, 255)
            emb.circle(x + 64, y0 + 104, 20, 255)
            emb.circle(x + 64, y0 + 104, 10, 0)
        pts = [(x, y0 + 236 + (0 if k % 2 else 44)) for k, x in enumerate(range(-64, W + 65, 64))]
        emb.line(pts, 18, 255)
        emb.line([(-5, y0 + 20), (W + 5, y0 + 20)], 10, 255)
        emb.line([(-5, y0 + 300), (W + 5, y0 + 300)], 10, 255)
    e = emb.get()
    cv.paint(lent.get(), col('4E3420'), .85)
    cv.paint(e, col('7B5333'), .9)
    cv.relief(e, .6, 1.6)
    cv.tone(.05 * noise(rng, 6))
    return cv.done()


TILES = {
    'mezyn-meander': (mezyn_meander, 710),
    'mezyn-chevron': (mezyn_chevron, 711),
    'mezhyrich-ochre': (mezhyrich_ochre, 712),
    'stone-grave': (stone_grave, 713),
    'trypillia-spiral': (trypillia_spiral, 720),
    'trypillia-earth': (trypillia_earth, 721),
    'trypillia-wave': (trypillia_wave, 722),
    'cucuteni-eyes': (cucuteni_eyes, 723),
    'corded-ware': (corded_ware, 724),
    'funnel-beaker': (funnel_beaker, 725),
    'scythian-stag': (scythian_stag, 730),
    'scythian-bronze': (scythian_bronze, 731),
    'scythian-plaques': (scythian_plaques, 732),
    'rams-horn-felt': (rams_horn_felt, 733),
    'zbruch-idol': (zbruch_idol, 740),
    'temple-rings': (temple_rings, 741),
    'finger-fibulae': (finger_fibulae, 742),
    'chernyakhiv-ware': (chernyakhiv_ware, 743),
    'korchak-clay': (korchak_clay, 744),
    'sown-field': (sown_field, 750),
    'sown-field-earth': (sown_field_earth, 751),
    'endless-lozenge': (endless_lozenge, 752),
    'tree-of-life': (tree_of_life_tile, 753),
    'berehynia': (berehynia_tile, 754),
    'running-water': (running_water, 755),
    'chip-rosettes': (chip_rosettes, 760),
    'chip-bands': (chip_bands, 761),
    'birch-bark': (birch_bark, 762),
}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--out', type=Path, default=Path(__file__).resolve().parent / 'historic')
    parser.add_argument('--only', nargs='*', choices=sorted(TILES))
    args = parser.parse_args()
    args.out.mkdir(parents=True, exist_ok=True)
    with (Path(__file__).resolve().parent / 'historic' / 'catalog.tsv').open(encoding='utf-8') as stream:
        built = {row['slug'] for row in csv.DictReader(stream, delimiter='\t')}
    for slug, (draw, seed) in TILES.items():
        if slug not in (args.only or built):
            continue
        M.finish(draw(np.random.default_rng(seed)), seed).save(args.out / (slug + '.webp'), quality=95, method=6)
        print(slug, flush=True)


if __name__ == '__main__':
    main()
