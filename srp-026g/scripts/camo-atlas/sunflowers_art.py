#!/usr/bin/env python3
"""Draw the five tiles of sunflowers/ (768 x 768 WebP): sunflower heads cut from public-domain and
openly licensed art (sunflowers/SOURCES.txt), laid over a ground drawn in each source's own style.

python3 sunflowers_art.py --sources DIR [--out DIR] [--only SLUG...]   (default: sunflowers/ here)
DIR holds the source files under the names in SOURCES (each checked by its SHA-256). Pillow, NumPy
and SciPy; the leaves, the mottle and the seamless reduction are motifs_art.py's.

Every head is drawn whole over the ground: no leaf is ever in front of a head. Each head is placed
with its eight wrapped copies, so the tile repeats with no seam.
"""
import argparse
import hashlib
import math
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageEnhance, ImageFilter
from scipy import ndimage

import motifs_art as M

HERE = Path(__file__).resolve().parent
W, SS, S = M.W, M.SS, M.S

# name: (file in --sources, its SHA-256)
SOURCES = {
    'besler': ('besler-001.jpg', '7cfd8cf723d926a12b724cc824bc7d8f56f0340619858e810d3b255c74f5a4c2'),
    'besler_gap': ('besler-flos-solis-maior-gap.jpg', 'fa247aa8f8129eb28b00c02ef1d108881a2b43ac06479934729896c9ddacc281'),
    'degraag': ('degraag-november-rp-p-1927-351.jpg', 'a3b97398637a25449b561bf2c269db264db8c61ae3093be8f120b73eb2050a19'),
    'davinaware': ('davinaware-sunflower-3160418226.jpg', '8065dfee0470a3fd12fa490a52c0805cffbddca78f3a4f38381c43f74740ba2a'),
    'bioart': ('nih-bioart-620.png', '3af9ab43acd023a3ec41917da2ac792c56cb661289a67c48e5dd62c96f3eb94b'),
    'cherry_rose': ('swallowtail-cherry-rose-38298351811.jpg', '00f46a9bbc9c6c8ba4fc9e8381208eca34374d4e2ae5651fec23190299e90744'),
    'bicolor': ('swallowtail-bicolor-17902813915.jpg', '27426a51569bf66e77c69d5ea8b08f31e69fde1ea6821adc16a936af8c75350d'),
}

# A head: its source, centre (fractions of the width and height), radius (fraction of the width),
# how it is taken ('cut': the petal colours with the disc, holes filled; 'circle': a soft disc, the
# print's own ground between the petals, inside the print's edge; 'gold': such a disc, its lightness
# mapped onto brown and gold), and (colour, contrast, brightness).
HEADS = {
    'besler': ('besler', .50, .33, .40, 'cut', (1.3, 1.1, 1.05)),
    'besler_gap': ('besler_gap', .49, .37, .41, 'cut', (1.3, 1.1, 1.05)),
    'degraag': ('degraag', .50, .495, .345, 'circle', (1.7, 1.3, 1.0)),
    'davinaware': ('davinaware', .50, .51, .46, 'gold', None),
    'bioart': ('bioart', .62, .24, .23, 'cut', None),
    'cherry_rose': ('cherry_rose', .48, .47, .45, 'cut', None),
    'bicolor': ('bicolor', .40, .42, .35, 'cut', None),
}

BIG = (190, 165, 146, 128, 112, 98, 86, 72)
DENSE = (140, 128, 118, 108, 100, 92, 86, 80, 74, 68, 62, 56)


def load(name, sources):
    file, digest = SOURCES[name]
    data = (sources / file).read_bytes()
    if hashlib.sha256(data).hexdigest() != digest:
        raise SystemExit(f'{file}: not the source listed (SHA-256)')
    img = Image.open(sources / file)
    if img.mode in ('RGBA', 'LA', 'P'):
        img = img.convert('RGBA')
        flat = Image.new('RGBA', img.size, (0, 0, 0, 255))
        flat.alpha_composite(img)
        img = flat
    return img.convert('RGB')


def cutout(key, sources):
    """The head as RGBA, square, the head's radius 1/2.3 of its side."""
    name, fx, fy, fr, mode, boost = HEADS[key]
    img = load(name, sources)
    w, h = img.size
    cx, cy, r = fx * w, fy * h, fr * w
    half = int(r * 1.15)
    x0, y0 = int(cx - half), int(cy - half)
    crop = img.crop((x0, y0, x0 + 2 * half, y0 + 2 * half))
    rgb = np.asarray(crop, dtype=np.float64)
    n = rgb.shape[0]
    yy, xx = np.mgrid[:n, :n]
    dist = np.hypot(xx - n / 2, yy - n / 2)
    if mode == 'cut':
        hsv = np.asarray(crop.convert('HSV'), dtype=np.float64)
        hue, sat, val = hsv[..., 0] * 360 / 255, hsv[..., 1], hsv[..., 2]
        m = (((hue <= 66) | (hue >= 330)) & (sat > 70) & (val > 60)) | (dist < r * .42)
        m = ndimage.binary_closing(m, iterations=2)
        m = ndimage.binary_fill_holes(m)
        m = ndimage.binary_opening(m, iterations=2)
        m &= dist < r * 1.08
        lab, _ = ndimage.label(m)
        if lab[n // 2, n // 2]:
            m = lab == lab[n // 2, n // 2]
        alpha = ndimage.gaussian_filter(ndimage.binary_fill_holes(m).astype(np.float64), .8)
    else:
        alpha = np.clip((r - dist) / 2.0, 0, 1)
    if mode == 'gold':
        L = rgb @ [.299, .587, .114] / 255
        lo, hi = np.percentile(L, 3), np.percentile(L, 97)
        t = np.clip((L - lo) / max(1e-3, hi - lo), 0, 1) * 3
        stops = np.array([[24, 14, 8], [92, 52, 16], [214, 140, 22], [246, 190, 40]], dtype=np.float64)
        i = np.minimum(t.astype(int), 2)
        rgb = stops[i] * (1 - (t - i)[..., None]) + stops[i + 1] * (t - i)[..., None]
    head = Image.fromarray(np.dstack([np.clip(rgb, 0, 255), alpha * 255]).astype(np.uint8), 'RGBA')
    if boost:
        a = head.split()[3]
        c = ImageEnhance.Color(head.convert('RGB')).enhance(boost[0])
        c = ImageEnhance.Contrast(c).enhance(boost[1])
        c = ImageEnhance.Brightness(c).enhance(boost[2])
        head = Image.merge('RGBA', (*c.split(), a))
    return head


def posterize(head, colours):
    a = head.split()[3]
    q = head.convert('RGB').filter(ImageFilter.MedianFilter(5)).quantize(
        colors=colours, method=Image.Quantize.MEDIANCUT, dither=Image.Dither.NONE).convert('RGB')
    return Image.merge('RGBA', (*q.split(), a))


def leaf_outline(rng, x, y, angle, length):
    """motifs_art.sun_leaf's outline: (spine, half widths, normal) and the closed outline."""
    t = np.linspace(0, 1, 70)
    bend = rng.uniform(-.18, .18)
    d = np.array([math.cos(angle), math.sin(angle)])
    n = np.array([-d[1], d[0]])
    spine = np.array([x, y]) + np.outer(t * length, d) + np.outer(bend * length * t * (1 - t), n)
    saw = 1 - .07 * np.abs((t * rng.uniform(13, 18)) % 1 - .5) * 2
    half = length * .40 / .476 * t ** .35 * (1 - t) ** .9 * saw
    outline = np.vstack([spine + np.outer(half, n), (spine - np.outer(half, n))[::-1]])
    return spine, half, n, d, outline


def inside(points, poly):
    """Which points [k,2] are inside the closed polygon [m,2] (even-odd rule)."""
    x, y = points[:, 0:1], points[:, 1:2]
    ax, ay = poly[:, 0], poly[:, 1]
    bx, by = np.roll(ax, -1), np.roll(ay, -1)
    cross = ((ay > y) != (by > y)) & (x < (bx - ax) * (y - ay) / np.where(by == ay, 1e-9, by - ay) + ax)
    return cross.sum(1) % 2 == 1


# --- grounds, each in its source's style; every leaf is drawn before the heads --------------------
def plate_ground(pen, rng):
    """Besler's plate: soft blue-green leaves with pale veins, over a dark earth."""
    pen.image.paste(Image.fromarray(np.repeat(np.repeat(M.ground(rng, M.rgb('2E2217 362A1C 3E3121')), SS, 0), SS, 1)))
    for count, size, colours in ((10, (210, 300), M.rgb('2F4034 34483A')), (8, (170, 250), M.rgb('445E4E 4E6B58 587563'))):
        for _ in range(count):
            c = colours[rng.integers(len(colours))]
            M.sun_leaf(pen, rng, rng.uniform(0, W), rng.uniform(0, W), rng.uniform(-math.pi, math.pi),
                       rng.uniform(*size), c, tuple(int(v * .86) for v in c), tuple(min(255, int(v * 1.35)) for v in c))


def woodcut_ground(pen, rng):
    """De Graag's woodcut: a brown block with gouge marks, dark leaves cut with pale veins."""
    pen.image.paste(Image.fromarray(np.repeat(np.repeat(M.ground(rng, M.rgb('3B2618 432C1C 4B3220')), SS, 0), SS, 1)))
    gouge = M.rgb('5A3D26')[0]
    for _ in range(500):
        x, y = rng.uniform(0, W, 2)
        a = rng.uniform(-.4, .4)
        length = rng.uniform(8, 22)
        pen.line([(x, y), (x + length * math.cos(a), y + length * math.sin(a))], rng.uniform(1.2, 2.4), gouge)
    ink, vein = M.rgb('1C120B C8A27A')
    for _ in range(12):
        spine, half, n, d, outline = leaf_outline(rng, rng.uniform(0, W), rng.uniform(0, W), rng.uniform(-math.pi, math.pi), rng.uniform(140, 220))
        pen.polygon(outline, ink)
        pen.line([tuple(p) for p in spine[4:-6]], 2.2, vein)
        for k in range(8, 56, 7):
            for s in (1, -1):
                j = min(69, k + 8)
                pen.line([tuple(spine[k]), tuple(spine[j] + n * s * half[j] * .75)], 1.6, vein)


def stipple_ground(pen, rng):
    """Davina's stipple: dark olive, leaves of light dots inside a dark outline."""
    pen.image.paste(Image.fromarray(np.repeat(np.repeat(M.ground(rng, M.rgb('2C301A 31361D 373C21')), SS, 0), SS, 1)))
    edge, fill, dot = M.rgb('15170C 3E4424 B7A55E')
    for _ in range(14):
        spine, half, n, d, outline = leaf_outline(rng, rng.uniform(0, W), rng.uniform(0, W), rng.uniform(-math.pi, math.pi), rng.uniform(180, 280))
        pen.polygon(outline, edge)
        centre = outline.mean(0)
        pen.polygon(centre + (outline - centre) * .92, fill)
        lo, hi = outline.min(0), outline.max(0)
        pts = rng.uniform(lo, hi, (int(np.prod(hi - lo) / 30), 2))
        pts = pts[inside(pts, centre + (outline - centre) * .88)]
        # denser towards the midrib, as a stipple shades
        far = np.min(np.hypot(*(pts[:, None, :] - spine[None, ::3, :]).transpose(2, 0, 1)), axis=1)
        keep = rng.random(len(pts)) < np.clip(1.1 - far / (half.max() + 1e-6), .15, 1)
        for x, y in pts[keep]:
            pen.circle(x, y, rng.uniform(.8, 1.4), dot)
        pen.line([tuple(p) for p in spine[4:-6]], 1.6, edge)


def flat_ground(colours, leaves):
    """Flat shapes: a mottle and leaves of one flat colour each, no veins (a vector drawing's look)."""
    def draw(pen, rng):
        pen.image.paste(Image.fromarray(np.repeat(np.repeat(M.ground(rng, colours), SS, 0), SS, 1)))
        for _ in range(12):
            c = leaves[rng.integers(len(leaves))]
            outline = leaf_outline(rng, rng.uniform(0, W), rng.uniform(0, W), rng.uniform(-math.pi, math.pi), rng.uniform(170, 270))[4]
            pen.polygon(outline, c)
    return draw


# slug: (heads, ground, sizes, seed, dark edge round each head (tile px), posterize colours)
TILES = {
    'sunflowers-earth': (['besler', 'besler_gap'], plate_ground, DENSE, 703, 1.5, 0),
    'sunflowers-woodcut': (['degraag'], woodcut_ground, BIG, 710, 0, 0),
    'sunflowers-stipple': (['davinaware'], stipple_ground, BIG, 712, 0, 0),
    'sunflowers-night': (['bioart'], flat_ground(M.rgb('121827 161D2E 1B2336'), M.rgb('17242C 1B2B33 203238')), BIG, 714, 1.5, 0),
    'sunflowers-red': (['cherry_rose', 'bicolor'], flat_ground(M.rgb('2E2217 362A1C 3E3121'), M.rgb('3A3020 2F3A22 433826')), BIG, 722, 1.5, 6),
}


def paste_wrapped(canvas, img, x, y):
    w, h = img.size
    for dx in (-S, 0, S):
        for dy in (-S, 0, S):
            px, py = int(round(x - w / 2 + dx)), int(round(y - h / 2 + dy))
            if px < S and py < S and px + w > 0 and py + h > 0:
                canvas.paste(img, (px, py), img)


def tile(slug, sources):
    pool, ground, sizes, seed, edge, flat = TILES[slug]
    pen = M.Pen((0, 0, 0))
    ground(pen, np.random.default_rng(seed + 50))
    rng = np.random.default_rng(seed)
    heads = {k: cutout(k, sources) for k in sorted(set(pool))}
    if flat:
        heads = {k: posterize(v, flat) for k, v in heads.items()}
    placed, gap = [], lambda a, b: np.hypot(*((np.subtract(a, b) + W / 2) % W - W / 2))
    for r in sizes:
        spacing, tries = .8, 0
        while True:
            p = rng.uniform(0, W, 2)
            if all(gap(p, q) > (r + rq) * spacing for q, rq in placed):
                placed.append((p, r))
                break
            tries += 1
            if tries % 400 == 0:
                spacing -= .03
    for (x, y), r in sorted(placed, key=lambda h: h[1]):
        head = heads[pool[rng.integers(len(pool))]]
        size = max(8, int(r * SS * 2.3))
        img = head.resize((size, size), Image.Resampling.LANCZOS).rotate(rng.uniform(-35, 35), resample=Image.Resampling.BICUBIC)
        if rng.random() < .5:
            img = img.transpose(Image.Transpose.FLIP_LEFT_RIGHT)
        if edge:
            rim = Image.new('RGBA', img.size, (30, 18, 8, 255))
            rim.putalpha(img.split()[3].filter(ImageFilter.MaxFilter(int(edge * SS) * 2 + 1)))
            paste_wrapped(pen.image, rim, x * SS, y * SS)
        paste_wrapped(pen.image, img, x * SS, y * SS)
    return M.finish(pen.finish(), seed)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--sources', required=True, type=Path)
    parser.add_argument('--out', type=Path, default=HERE / 'sunflowers')
    parser.add_argument('--only', nargs='*', choices=sorted(TILES))
    args = parser.parse_args()
    args.out.mkdir(parents=True, exist_ok=True)
    for slug in TILES:
        if args.only and slug not in args.only:
            continue
        tile(slug, args.sources).save(args.out / (slug + '.webp'), quality=95, method=6)
        print(slug, flush=True)


if __name__ == '__main__':
    main()
