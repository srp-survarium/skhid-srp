#!/usr/bin/env python3
"""Draw the seven tiles of slavic/ (768 x 768 WebP): Slavic folk and myth camouflages.

python3 slavic_art.py --sources DIR [--out DIR] [--only SLUG...]   (default: slavic/ beside this script)
Pillow, NumPy and SciPy, with historic_art.py's and motifs_art.py's tools. Five tiles are our own
drawings with no input file (Hutsul Kilim, Firebird, Sirin and Alkonost, Perun's Oak, Mokosh).
Two are cut from public-domain pictures (slavic/SOURCES.txt): DIR holds them under the names in
SOURCES, each checked by its SHA-256. A picture is made to repeat by wrapping its opposite edges
over each other along the seam where they match best (a minimum-cost cut), not by fading.
Written 2026-12-07; with NumPy 2.4.4, SciPy 1.17.1 and Pillow 12.2.0 it reproduces the tiles byte
for byte.

One tile is 12 cm of a gun (camo_scale 4.0); every drawn shape is drawn with its wrapped copies
at twice the size, so each tile repeats with no seam.
"""
import argparse
import csv
import hashlib
import math
from pathlib import Path

import numpy as np
from PIL import Image, ImageOps
from scipy.ndimage import gaussian_filter

import motifs_art as M
from historic_art import (W, S, SS, XX, YY, Canvas, Mask, col, soft, wrapd, noise, blend_ground,  # noqa: F401
                          bezier, spiral, chaikin, place)

HERE = Path(__file__).resolve().parent
TAU = 2 * math.pi

# name: (file in --sources, its SHA-256)
SOURCES = {
    'bilibin': ('Firebird__big_.jpeg', 'ebbec23ee9e3710505c7e32429b2c16a2a32024ce9d761ef6488abd7017ba492'),
    'kurpie': ('kurpie-gwiazda-1933.jpg', '49fc2da099be355e89cf4b1944ad9cf3dbdf08b13ba7e4766f0942e645290477'),
}


# --- brush strokes and woven or stitched cells (as drawn for the options sheet, 2026-12-07) -----
def drop(p0, p1, bend=0.0, width=20.0, shape=.7, n=28):
    """A brush stroke: a round fat end at p0 tapering to a point at p1, its spine bent sideways."""
    p0, p1 = np.asarray(p0, float), np.asarray(p1, float)
    d = p1 - p0
    L = max(1e-6, np.linalg.norm(d))
    u = d / L
    nrm = np.array([-u[1], u[0]])
    ctrl = (p0 + p1) / 2 + nrm * bend * L
    t = np.linspace(0, 1, n)[:, None]
    spine = (1 - t) ** 2 * p0 + 2 * (1 - t) * t * ctrl + t * t * p1
    tang = 2 * (1 - t) * (ctrl - p0) + 2 * t * (p1 - ctrl)
    tang /= np.maximum(np.linalg.norm(tang, axis=1, keepdims=True), 1e-9)
    side = np.stack([-tang[:, 1], tang[:, 0]], 1)
    tt = t[:, 0]
    w = width / 2 * (1 - tt) ** shape * np.sqrt(np.clip(tt * 6, 0, 1) * .85 + .15)
    # The round end behind p0, from the right side back round to the left.
    a = np.linspace(3 * math.pi / 2, math.pi / 2, 10)[:, None]
    cap = p0 + w[0] * (np.cos(a) * u[None] + np.sin(a) * nrm[None])
    left = spine + side * w[:, None]
    right = spine - side * w[:, None]
    return np.vstack([left, right[::-1], cap])


def stroke(pen, p0, p1, bend=0.0, width=20.0, shape=.7, fill=255):
    pen.polygon(drop(p0, p1, bend, width, shape), fill)


def polar(c, r, a):
    return np.asarray(c, float) + r * np.array([math.cos(a), math.sin(a)])


class Layers:
    """Named masks painted in order onto a canvas."""

    def __init__(self, *names):
        self.m = {n: Mask() for n in names}

    def __getitem__(self, k):
        return self.m[k]

    def paint(self, cv, colours):
        for name, colour in colours:
            cv.paint(self.m[name].get(), col(colour) if isinstance(colour, str) else colour)


def stitched(cells, palette, cell=12, ground='CFC3A3'):
    """cells: (64, 64) int array, 0 = linen; each stitch a cross."""
    cv = Canvas(blend_ground(np.random.default_rng(5), ground, ground, contrast=0))
    gx, gy = XX % cell, YY % cell
    cross = np.maximum(soft(np.abs(gx - gy) / math.sqrt(2) - 1.6), soft(np.abs(gx + gy - cell) / math.sqrt(2) - 1.6))
    cross = np.maximum(cross, .55)
    ix = (XX // cell).astype(int) % cells.shape[1]
    iy = (YY // cell).astype(int) % cells.shape[0]
    c = cells[iy, ix]
    for k, hexc in enumerate(palette, start=1):
        cv.paint((c == k) * cross, col(hexc))
    weave = .04 * np.cos(2 * math.pi * XX / 4) * np.cos(2 * math.pi * YY / 4)
    cv.tone(weave)
    return cv


def kilim(colours, cells, px=16, ground_rib=True):
    rng = np.random.default_rng(3)
    ix = (XX // px).astype(int) % cells.shape[1]
    iy = (YY // px).astype(int) % cells.shape[0]
    pal = np.array([col(h) for h in colours])
    cv = Canvas(pal[cells[iy, ix]])
    rib = .07 * np.cos(2 * math.pi * YY / 6) + .04 * noise(rng, 90)
    cv.tone(rib)
    return cv.done()


def stepped(n, cx, cy, period_x, period_y):
    yy, xx = np.mgrid[:n, :n]
    dx = np.abs((xx - cx + period_x / 2) % period_x - period_x / 2)
    dy = np.abs((yy - cy + period_y / 2) % period_y - period_y / 2)
    return dx + dy


def hutsul_kilim(rng, colours=('1C1816', 'A23324', 'D88A2E', '3F6B3A', 'D9CDB0')):
    n = 48
    d1 = stepped(n, 12, 12, 24, 24)
    d2 = stepped(n, 0, 0, 24, 24)
    cells = np.zeros((n, n), int)
    cells[d1 <= 11] = 1
    cells[d1 <= 8] = 2
    cells[d1 <= 5] = 3
    cells[d1 <= 2] = 4
    cells[d2 <= 4] = 3
    cells[d2 <= 1] = 4
    return kilim(colours, cells)


def hutsul_kilim_earth(rng):
    return hutsul_kilim(rng, ('2A2620', '6B4A2E', '8E7A4E', '4E5A36', 'B0A27E'))


def bird_maiden(L, x, y, s, mirror, body, wing):
    P = lambda pts: place(pts, x, y, s, 0, mirror)
    torso = chaikin([(-.3, .05), (-.1, -.1), (.1, -.12), (.18, -.05), (.12, .1), (-.05, .16), (-.3, .14)], 2)
    L[body].polygon(P(torso), 255)
    tail = chaikin([(-.28, .06), (-.55, -.05), (-.6, .1), (-.55, .25), (-.28, .14)], 2)
    L[wing].polygon(P(tail), 255)
    wing_pts = chaikin([(-.1, -.06), (0, -.3), (-.2, -.5), (-.36, -.36), (-.3, -.1)], 2)
    L[wing].polygon(P(wing_pts), 255)
    for k in range(4):
        L['line'].line(P([(-.08 - .06 * k, -.1), (-.16 - .05 * k, -.36 + .04 * k)]), s * .012, 255)
    L['face'].circle(*P([(.17, -.22)])[0], s * .085, 255)                    # head
    L[body].polygon(P([(.08, -.24), (.17, -.38), (.26, -.24)]), 255)          # crown
    for k in range(3):
        L['gold'].circle(*P([(.11 + .06 * k, -.37 + (.04 if k != 1 else 0))])[0], s * .018, 255)
    L['hair'].polygon(P(chaikin([(.09, -.24), (.1, -.14), (.06, -.04), (.12, -.1), (.16, -.28)], 1)), 255)
    for lx in (-.05, .05):
        L['line'].line(P([(lx, .14), (lx + .02, .3), (lx + .08, .32)]), s * .02, 255)


def sirin_alkonost(rng):
    cv = Canvas(blend_ground(rng, '2B2A22', '34322A', contrast=1))
    L = Layers('blue', 'red', 'wingb', 'wingr', 'face', 'hair', 'gold', 'line')
    for r in range(3):
        for c in range(2):
            sirin = (r + c) % 2 == 0
            bird_maiden(L, c * 384 + 192 + (96 if r % 2 else -96), r * 256 + 140, 300, c == 1,
                        'blue' if sirin else 'red', 'wingb' if sirin else 'wingr')
    for r in range(3):
        band = soft(np.abs(wrapd(YY - (r * 256 + 240), W)) - 3)
        cv.paint(band, col('A88B4A'))
    L.paint(cv, [('wingb', '2F4A5E'), ('wingr', '6E2A22'), ('blue', '3E6680'), ('red', '9A3A2A'),
                 ('hair', '2A1E16'), ('face', 'D8C3A0'), ('gold', 'C9A24A'), ('line', '1E1A16')])
    return cv.done()


OAK = chaikin([(0, 0), (.1, -.08), (.16, -.02), (.26, -.12), (.34, -.04), (.46, -.12), (.54, -.03),
               (.66, -.1), (.76, -.02), (1, 0), (.76, .02), (.66, .1), (.54, .03), (.46, .12), (.34, .04),
               (.26, .12), (.16, .02), (.1, .08)], 2)


def thunder_mark(pen, x, y, r, fill=255):
    """The static six-petal rosette in a circle (allowed): petals are vesicas, straight on their axes."""
    a = np.linspace(0, 2 * math.pi, 48)
    pen.line(np.stack([x + r * np.cos(a), y + r * np.sin(a)], 1), r * .1, fill)
    for k in range(6):
        b = k * math.pi / 3
        pts = place(chaikin([(0, 0), (.5, -.16), (1, 0), (.5, .16)], 2), x, y, r * .92, b)
        pen.polygon(pts, fill)


def perun_oak(rng):
    cv = Canvas(blend_ground(rng, '2E3420', '3A4128', contrast=1.3))
    L = Layers('leaf1', 'leaf2', 'leaf3', 'acorn', 'cap', 'mark')
    for _ in range(42):
        x, y = rng.uniform(0, W, 2)
        layer = ('leaf1', 'leaf2', 'leaf3')[rng.integers(3)]
        L[layer].polygon(place(OAK * [1, 2.6], x, y, rng.uniform(130, 180), rng.uniform(0, 2 * math.pi)), 255)
    for _ in range(14):
        x, y = rng.uniform(0, W, 2)
        a = rng.uniform(0, 2 * math.pi)
        L['acorn'].ellipse(x, y, 13, 19, a)
        L['cap'].ellipse(*polar((x, y), -12, a + math.pi / 2), 15, 9, a)
    for x, y in ((192, 192), (576, 576)):
        thunder_mark(L['mark'], x, y, 52)
    L.paint(cv, [('leaf1', '4E5A2E'), ('leaf2', '5F6B36'), ('leaf3', '3F4A26'), ('acorn', '8A6A3A'),
                 ('cap', '4A3A22'), ('mark', 'B08A45')])
    cv.relief(L['mark'].get(), .5, 1.2)
    return cv.done()


def mokosh(rng):
    n = 64
    cells = np.zeros((n, n), int)
    fig = ["....RR....", "...RRRR...", "....RR....", "R..RRRR..R", "RR.RRRR.RR", ".RRRRRRRR.",
           "...RRRR...", "..RRRRRR..", ".RRRRRRRR.", "RRRRRRRRRR", "...R..R...", "..RR..RR.."]
    horse = ["..........K.", ".........KK.", "KKKKKKKKKK..", ".KKKKKKKKK..", ".KKKKKKKK...", ".K.K...K.K..", ".K.K...K.K.."]
    def put(pat, x0, y0, flip=False):
        for j, row in enumerate(pat):
            for i, ch in enumerate(row[::-1] if flip else row):
                if ch != '.':
                    cells[(y0 + j) % n, (x0 + i) % n] = 1 if ch == 'R' else 2
    for bx in (0, 32):
        for by in (4, 36):
            put([r.replace('.', '.') for r in fig], bx + 11, by + 2)
            put(horse, bx + 0, by + 8)
            put(horse, bx + 20, by + 8, True)
    yy = np.arange(n)
    for r in (0, 1, 32, 33):
        cells[r, ::2] = 2
    return stitched(cells, ('8E2A1E', '2A2420'), 12, 'BDB08E').done()


# --- Firebird (Zhar-ptitsa) ----------------------------------------------------------------------
FB_BODY = chaikin([(-.2, .05), (-.06, -.05), (.07, -.09), (.13, -.17), (.15, -.27), (.2, -.36), (.27, -.385),
                   (.315, -.34), (.28, -.3), (.245, -.22), (.225, -.09), (.16, .04), (.03, .11), (-.12, .11)], 3)


def firebird(L, x, y, s, mirror):
    """A firebird in profile: a long S-necked body, a raised wing of three feather rows, a crest, and
    seven tail plumes streaming back, each barbed along its quill and ending in an eye."""
    P = lambda pts: place(pts, x, y, s, 0, mirror)
    for k in range(7):                                    # tail, back to front
        a = math.radians(-38 + 13 * k)                    # the eyes on an arc behind the bird
        end = np.array([-.18 - .78 * math.cos(a), .05 + .78 * math.sin(a)])
        base = np.array([-.16, .05])
        quill = bezier(base, base + [-.28, -.2 + .05 * k], end + [.2, -.14], end, 40)
        L['quill'].line(P(quill), s * .014, 255)
        tang = np.gradient(quill, axis=0)
        for i in range(5, 36, 2):
            t = tang[i] / max(1e-9, np.linalg.norm(tang[i]))
            n = np.array([-t[1], t[0]])
            f = i / 40
            for sd in (1, -1):
                tip = quill[i] + (n * sd * .8 - t * .6) * .07 * (1.1 - .5 * f)
                stroke(L['barb' if k % 2 else 'barb2'], P([tip])[0], P([quill[i]])[0], .25 * sd, s * .024)
        for r, layer in ((.068, 'gold'), (.05, 'blue'), (.022, 'ink2')):
            L[layer].circle(*P([end])[0], s * r, 255)
        mid = quill[24]
        for r, layer in ((.03, 'gold'), (.018, 'blue')):
            L[layer].circle(*P([mid])[0], s * r, 255)
    shoulder = np.array([.04, -.06])                       # wing: primaries, secondaries, coverts
    for row, (n, length, width, layer) in enumerate(((7, .34, .07, 'wing'), (6, .23, .065, 'body'), (5, .13, .06, 'barb2'))):
        for i in range(n):
            a = math.radians(196 + i * (58 / max(1, n - 1)))
            tip = shoulder + length * np.array([math.cos(a), math.sin(a)])
            stroke(L[layer], P([tip])[0], P([shoulder + (tip - shoulder) * .15])[0], .12, s * width)
    L['body'].polygon(P(FB_BODY), 255)
    for i in range(5):                                    # breast scallops
        for j in range(3):
            c = np.array([.0 + .045 * i, -.02 + .04 * j - .015 * i])
            arc = np.array([c + .022 * np.array([math.cos(a), math.sin(a)]) for a in np.linspace(.3, math.pi - .3, 8)])
            L['scallop'].line(P(arc), s * .007, 255)
    for k in range(3):                                    # crest
        tip = np.array([.2 + .05 * k, -.5 - .02 * k])
        L['quill'].line(P([(.26, -.38), tip]), s * .01, 255)
        L['gold'].circle(*P([tip])[0], s * .02, 255)
    L['gold'].polygon(P([(.305, -.36), (.375, -.338), (.31, -.325)]), 255)
    L['ink2'].circle(*P([(.275, -.348)])[0], s * .013, 255)
    for lx in (.02, .08):
        L['gold'].line(P([(lx, .1), (lx + .02, .2), (lx + .06, .21)]), s * .012, 255)


def firebird_tile(rng, ground='15121A'):
    cv = Canvas(blend_ground(rng, ground, ground, contrast=0))
    names = ('quill', 'barb', 'barb2', 'gold', 'blue', 'ink2', 'wing', 'body', 'scallop')
    L = Layers(*names)
    for r in range(2):
        for c in range(2):
            firebird(L, c * 384 + 262 - (140 if r else 0), r * 384 + 200, 285, r == 1)
    whole = np.maximum.reduce([L[n].get() for n in names])
    outline = np.clip(gaussian_filter(whole, 2.2 * SS, mode='wrap') * 4, 0, 1)
    cv.paint(outline, col('0B090D'))
    L.paint(cv, [('quill', '8E4A20'), ('barb2', 'B8622A'), ('barb', 'D9902F'), ('wing', 'A8261E'), ('body', 'C9452A'),
                 ('scallop', '8E2A1C'), ('gold', 'E8C45A'), ('blue', '2E5E8E'), ('ink2', '0B090D')])
    return cv.done()


# --- Pictures made to repeat --------------------------------------------------------------------
def load_source(sources, name):
    path = Path(sources) / SOURCES[name][0]
    data = path.read_bytes()
    if hashlib.sha256(data).hexdigest() != SOURCES[name][1]:
        raise ValueError(f'{path}: not the expected file')
    Image.MAX_IMAGE_PIXELS = 400_000_000
    return ImageOps.exif_transpose(Image.open(path)).convert('RGB')


def seam(cost, start=None):
    """The cheapest path down the rows of cost (one column per row, moving at most one column a row);
    with start, the path begins and is drawn back to that column at the end."""
    h, w = cost.shape
    acc = cost.copy()
    if start is not None:
        acc[0] = np.where(np.arange(w) == start, acc[0], 1e18)
    back = np.zeros((h, w), int)
    for y in range(1, h):
        prev = np.stack([np.roll(acc[y - 1], 1), acc[y - 1], np.roll(acc[y - 1], -1)])
        prev[0, 0] = prev[2, -1] = 1e18
        k = prev.argmin(0)
        back[y] = np.arange(w) + k - 1
        acc[y] += prev[k, np.arange(w)]
    end = acc[-1] + (0 if start is None else np.abs(np.arange(w) - start) * cost.mean() * 20)
    path = np.zeros(h, int)
    path[-1] = end.argmin()
    for y in range(h - 1, 0, -1):
        path[y - 1] = back[y, path[y]]
    return path, end.min()


def wrap_columns(img, size, overlap, periodic_seam=False):
    """img (rows, size + overlap): columns [0, size) made to repeat. The first `overlap` columns
    become the strip past the right edge where it is cheaper, cut along the best seam, feathered."""
    a, b = img[:, :overlap], img[:, size:size + overlap]
    cost = gaussian_filter(((a - b) ** 2).sum(2), 1.5)
    if periodic_seam:
        path = min((seam(cost, s0) for s0 in range(4, overlap - 4, 8)), key=lambda p: p[1])[0]
    else:
        path = seam(cost)[0]
    j = np.arange(overlap)[None, :]
    m = np.clip((j - path[:, None]) / 4 + .5, 0, 1)[..., None]      # 1: own columns, 0: the strip
    out = img[:, :size].copy()
    out[:, :overlap] = a * m + b * (1 - m)
    return out


def picture_tile(img, left, top, side, overlap=128):
    """The square (left, top, side) of img at 768 px, its edges wrapped into the next `overlap` px."""
    scale = 768 / side
    extra = int(round(overlap / scale))
    crop = img.crop((left, top, left + side + extra, top + side + extra))
    big = np.asarray(crop.resize((768 + overlap, 768 + overlap), Image.Resampling.LANCZOS), dtype=np.float64)
    rows = wrap_columns(big, 768, overlap)                                    # (768 + o, 768)
    cols = wrap_columns(rows.transpose(1, 0, 2), 768, overlap, True)          # (768, 768) transposed
    return np.clip(cols.transpose(1, 0, 2), 0, 255).astype(np.uint8)


def bilibin_firebird(sources):
    return picture_tile(load_source(sources, 'bilibin'), 1950, 0, 1260)


def kurpie_star(sources):
    return picture_tile(load_source(sources, 'kurpie'), 369, 369, 1722)


# slug: (draw, seed or None for a picture)
TILES = {
    'hutsul-kilim': (hutsul_kilim_earth, 820),
    'firebird': (firebird_tile, 901),
    'sirin-alkonost': (sirin_alkonost, 902),
    'perun-oak': (perun_oak, 903),
    'mokosh': (mokosh, 906),
    'bilibin-firebird': (bilibin_firebird, None),
    'kurpie-star': (kurpie_star, None),
}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--sources', type=Path)
    parser.add_argument('--out', type=Path, default=HERE / 'slavic')
    parser.add_argument('--only', nargs='*', choices=sorted(TILES))
    args = parser.parse_args()
    args.out.mkdir(parents=True, exist_ok=True)
    with (HERE / 'slavic' / 'catalog.tsv').open(encoding='utf-8') as stream:
        built = {row['slug'] for row in csv.DictReader(stream, delimiter='\t')}
    for slug, (draw, seed) in TILES.items():
        if slug not in (args.only or built):
            continue
        if seed is None:
            if args.sources is None:
                parser.error(f'{slug} needs --sources')
            Image.fromarray(draw(args.sources)).save(args.out / (slug + '.webp'), quality=95, method=6)
        else:
            M.finish(draw(np.random.default_rng(seed)), seed).save(args.out / (slug + '.webp'), quality=95, method=6)
        print(slug, flush=True)


if __name__ == '__main__':
    main()
