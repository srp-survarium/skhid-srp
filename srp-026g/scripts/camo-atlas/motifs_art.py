#!/usr/bin/env python3
"""Draw the seven tiles of motifs/ (768 x 768 WebP): drawn motifs and graphic prints.

python3 motifs_art.py [--out DIR] [--only SLUG...]   (default: motifs/ beside this script)
Pillow, NumPy and SciPy. No input files: every shape and colour comes from this file and its
seeds. Written 2026-11-29 for camo-atlas@6, Sunflowers 2026-12-06 for camo-atlas@12; with NumPy
2.4.4, SciPy 1.17.1 and Pillow 12.2.0 or 13.0.0 it reproduces the tiles byte for byte.

Each tile is drawn at twice its size and every shape at its eight wrapped copies too, so the
tile repeats with no seam; it is reduced from a wrapped border. The motifs are kept large (a
moth, a tree, a flower is a fifth to a third of the tile) so that they still read on a weapon,
where one tile is 12 cm of the gun (camo_scale 4.0). As in initial_art.py, the only shading
is a faint print mottle and weave: the game lights the cloth.
"""
import argparse
import math
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw
from scipy.ndimage import map_coordinates
from scipy.spatial import cKDTree

W = 768
SS = 2
S = W * SS
Y, X = np.mgrid[:W, :W].astype(np.float64) / W


def rgb(hexes):
    return [tuple(bytes.fromhex(h)) for h in hexes.split()]


def field(rng, nx, ny=None, size=W):
    """Smooth periodic noise in [-1, 1] over a size x size tile."""
    ny = ny or nx
    values = rng.uniform(-1, 1, (ny, nx))
    y, x = np.mgrid[:size, :size] / size
    return map_coordinates(values, [y * ny, x * nx], order=3, mode='grid-wrap')


def chaikin(points, rounds=3, closed=True):
    p = np.asarray(points, dtype=np.float64)
    for _ in range(rounds):
        q = np.roll(p, -1, axis=0) if closed else p[1:]
        a = p if closed else p[:-1]
        new = np.empty((2 * len(a), 2))
        new[0::2] = .75 * a + .25 * q
        new[1::2] = .25 * a + .75 * q
        p = new if closed else np.vstack([p[:1], new, p[-1:]])
    return p


def place(points, x, y, size, angle=0.0, mirror=False):
    p = np.asarray(points, dtype=np.float64) * size
    if mirror:
        p = p * [-1, 1]
    c, s = math.cos(angle), math.sin(angle)
    return p @ np.array([[c, s], [-s, c]]) + [x, y]


class Pen:
    """Draws in tile pixels (0..W) onto the supersampled canvas, each shape with its wrapped copies."""

    def __init__(self, ground):
        self.image = Image.new('RGB', (S, S), ground)
        self.draw = ImageDraw.Draw(self.image)

    def _copies(self, points):
        p = np.asarray(points, dtype=np.float64) * SS
        lo, hi = p.min(axis=0), p.max(axis=0)
        for i in range(math.ceil(-hi[0] / S), math.floor((S - lo[0]) / S) + 1):
            for j in range(math.ceil(-hi[1] / S), math.floor((S - lo[1]) / S) + 1):
                yield [tuple(v) for v in p + [i * S, j * S]]

    def polygon(self, points, fill):
        for copy in self._copies(points):
            self.draw.polygon(copy, fill=fill)

    def circle(self, x, y, r, fill):
        for copy in self._copies([(x - r, y - r), (x + r, y + r)]):
            self.draw.ellipse(copy, fill=fill)

    def line(self, points, width, fill):
        for copy in self._copies(points):
            self.draw.line(copy, fill=fill, width=max(1, round(width * SS)), joint='curve')

    def finish(self):
        return reduce(np.asarray(self.image))


def reduce(big):
    """The supersampled tile at W, filtered across its wrapped edges."""
    pad = 8 * SS
    wrapped = np.pad(big, ((pad, pad), (pad, pad), (0, 0)), mode='wrap')
    small = Image.fromarray(wrapped).resize(((S + 2 * pad) // SS,) * 2, Image.Resampling.LANCZOS)
    return np.asarray(small)[pad // SS:pad // SS + W, pad // SS:pad // SS + W]


def ground(rng, colours, scales=((3, .62), (5, .30), (11, .12)), cuts=(-.18, .22)):
    """Broad mottled ground: periodic noise quantized into len(colours) flat print levels."""
    n = sum(weight * field(rng, k) for k, weight in scales)
    level = np.digitize(n, cuts)
    return np.asarray(colours, dtype=np.uint8)[level]


def jittered(rng, cols, rows, jitter, half_drop=True):
    """Lattice points over the tile, every other column dropped half a row."""
    for c in range(cols):
        for r in range(rows):
            x = (c + .5) * W / cols + rng.uniform(-jitter, jitter) * W / cols
            y = (r + .5 + (.5 * (c % 2) if half_drop else 0)) * W / rows + rng.uniform(-jitter, jitter) * W / rows
            yield x % W, y % W


# --- Moth Hour -----------------------------------------------------------------------------
FOREWING = chaikin([(.02, -.05), (.14, -.21), (.36, -.31), (.53, -.30), (.50, -.17), (.38, -.03), (.06, .04)])
HINDWING = chaikin([(.03, .01), (.22, .02), (.37, .11), (.36, .27), (.22, .35), (.09, .27), (.02, .13)])
BODY = chaikin([(0, -.19), (.04, -.13), (.045, .05), (.025, .25), (0, .29), (-.025, .25), (-.045, .05), (-.04, -.13)])


def moth(pen, x, y, size, angle, wing, band, spot, ink):
    for mirror in (False, True):
        at = lambda pts: place(pts, x, y, size, angle, mirror)
        root = np.array([.04, 0])
        pen.polygon(at(HINDWING), band)
        pen.polygon(at(root + (HINDWING - root) * .78), wing)
        sx, sy = .22, .19
        pen.circle(*at([(sx, sy)])[0], .075 * size, spot)
        pen.circle(*at([(sx, sy)])[0], .042 * size, ink)
        pen.polygon(at(FOREWING), wing)
        pen.polygon(at(root + (FOREWING - root) * [.86, .80] + [0, -.012]), band)
        pen.polygon(at(root + (FOREWING - root) * [.62, .58] + [0, -.02]), wing)
        pen.circle(*at([(.36, -.17)])[0], .028 * size, spot)
        antenna = chaikin([(.01, -.17), (.05, -.27), (.12, -.33), (.17, -.35)], 2, closed=False)
        pen.line(at(antenna), .014 * size, ink)
    pen.polygon(place(BODY, x, y, size, angle), ink)


def moth_hour(rng):
    sky = rgb('1C2038 232945 2C3352')
    wing, rose, ochre, bone, ink = rgb('5C3B5D 9A5A5E C48E3E E6D9BA 15131D')
    schemes = [(wing, ochre, bone), (rose, wing, bone), (ochre, rose, bone), (wing, rose, ochre)]
    pen = Pen((0, 0, 0))
    pen.image = Image.fromarray(np.repeat(np.repeat(ground(rng, sky), SS, 0), SS, 1))
    pen.draw = ImageDraw.Draw(pen.image)
    for x, y in jittered(rng, 4, 4, .14):
        angle = rng.uniform(-.55, .55) + (math.pi if rng.random() < .3 else 0)
        w, b, s = schemes[rng.integers(len(schemes))]
        moth(pen, x, y, rng.uniform(158, 190), angle, w, b, s, ink)
    # Small moths in some of the gaps.
    for x, y in jittered(rng, 4, 4, .10):
        if rng.random() < .45:
            w, b, s = schemes[rng.integers(len(schemes))]
            moth(pen, (x + W / 8) % W, (y + W / 8) % W, rng.uniform(62, 80), rng.uniform(-math.pi, math.pi), w, b, s, ink)
    return pen.finish()


# --- Bracken --------------------------------------------------------------------------------
def frond(pen, rng, x, y, angle, length, colour, bend):
    """A fern frond: a bent stalk with alternate lobed leaflets, longest near a third of the way."""
    t = np.linspace(0, 1, 60)
    d = np.array([math.cos(angle), math.sin(angle)])
    n = np.array([-d[1], d[0]])
    spine = np.array([x, y]) + np.outer(t * length, d) + np.outer(bend * length * t * t, n)
    tangent = np.gradient(spine, axis=0)
    tangent /= np.linalg.norm(tangent, axis=1)[:, None]
    width = length * .014
    left = spine + np.outer(width * (1 - t) + 1, n)
    right = spine - np.outer(width * (1 - t) + 1, n)
    pen.polygon(np.vstack([left, right[::-1]]), colour)
    side = 1
    for k in np.arange(.06, .97, .042):
        i = int(k * (len(t) - 1))
        reach = length * .27 * math.sin(math.pi * (.08 + .92 * k)) ** .8 * (1.05 - .55 * k)
        if reach < 6:
            continue
        tx, ty = tangent[i]
        nx, ny = -ty, tx
        a = math.atan2(ty, tx) + side * 1.0
        u = np.array([math.cos(a), math.sin(a)])
        v = np.array([-u[1], u[0]])
        s = np.linspace(0, 1, 28)
        lobes = max(2, int(reach / 9))
        half = reach * .17 * (1 - s) ** .7 * np.sin(np.pi / 2 * np.minimum(1, s * 4)) ** .5
        half = half * (.68 + .32 * np.abs(np.sin(s * np.pi * lobes)))
        centre = spine[i] + np.outer(s * reach, u) + np.outer(side * .12 * reach * s * s, v * -1)
        outline = np.vstack([centre + half[:, None] * v, (centre - half[:, None] * v)[::-1]])
        pen.polygon(outline, colour)
        side = -side


def bracken(rng):
    sand = rgb('8E7A54 A5916A BDAA80')
    umber, olive, moss, rust = rgb('3A3122 5D6034 7E7F43 9A532F')
    pen = Pen((0, 0, 0))
    pen.image = Image.fromarray(np.repeat(np.repeat(ground(rng, sand), SS, 0), SS, 1))
    pen.draw = ImageDraw.Draw(pen.image)
    for colours, count, sizes in (((umber, umber, olive), 10, (300, 430)), ((olive, moss, rust, olive), 12, (230, 360))):
        for _ in range(count):
            frond(pen, rng, rng.uniform(0, W), rng.uniform(0, W), rng.uniform(-math.pi, math.pi),
                  rng.uniform(*sizes), colours[rng.integers(len(colours))], rng.uniform(-.35, .35))
    return pen.finish()


# --- Linocut Pines ----------------------------------------------------------------------------
def pine(pen, rng, x, base, height, colour, carve, trunk):
    pen.polygon([(x - height * .035, base - height * .14), (x + height * .035, base - height * .14),
                 (x + height * .04, base), (x - height * .04, base)], trunk)
    tiers = int(rng.integers(3, 5))
    top = base - height
    for k in range(tiers):
        f = (k + 1) / tiers
        apex = top + height * .72 * k / tiers
        bottom = top + height * (.30 + .58 * f)
        half = height * (.13 + .19 * f)
        teeth = int(rng.integers(4, 7))
        edge = []
        for j in range(teeth * 2 + 1):
            px = x + half - j * (2 * half / (teeth * 2))
            py = bottom - (height * .055 if j % 2 else 0)
            edge.append((px, py))
        pen.polygon([(x, apex)] + edge, colour)
        # The carved highlight: a gouged line along each tier's lower edge.
        lift = height * .07
        cut = [(px + (x - px) * .18, py - lift - (height * .02 if i % 2 else 0)) for i, (px, py) in enumerate(edge[1:-1])]
        pen.line(cut[::2], max(2.0, height * .016), carve)
        pen.line([(x + (px - x) * .25, apex + (py - apex) * .35) for px, py in edge[2:-2:4]] + [(x, apex + height * .06)], max(1.6, height * .012), carve)


def linocut_pines(rng):
    night, gouge, spruce, moss, fern, rust, lichen, bark = rgb('162A2F 22393C 2E5A4D 4C7452 6A8957 A35A36 B3C19A 1B2224')
    pen = Pen(night)
    # Gouge marks of the cleared block between the trees.
    for _ in range(420):
        x, y = rng.uniform(0, W, 2)
        length = rng.uniform(6, 18)
        pen.line([(x, y), (x + length, y + rng.uniform(-1.5, 1.5))], rng.uniform(1.4, 2.6), gouge)
    for _ in range(70):
        pen.circle(rng.uniform(0, W), rng.uniform(0, W), rng.uniform(1.6, 2.8), lichen)
    rows, cols = 6, 6
    for r in range(rows):
        for c in range(cols):
            x = (c + .5 * (r % 2) + rng.uniform(-.22, .22)) * W / cols
            base = (r + 1) * W / rows + rng.uniform(-10, 6)
            colour = rust if rng.random() < .1 else (spruce, moss, fern)[rng.integers(3)]
            pine(pen, rng, x, base, rng.uniform(128, 190), colour, lichen, bark)
    return pen.finish()


# --- Folk Cut ---------------------------------------------------------------------------------
PETAL = chaikin([(0, 0), (.09, -.10), (.11, -.26), (0, -.40), (-.11, -.26), (-.09, -.10)])
LEAF = chaikin([(0, 0), (.10, -.07), (.25, -.07), (.40, 0), (.25, .07), (.10, .07)])
TULIP_SIDE = chaikin([(0, 0), (.10, -.05), (.20, -.20), (.18, -.36), (.10, -.24), (.02, -.14)])


def tulip(pen, x, y, size, stem, petal, inner, eye, ink):
    pen.polygon(place([(-.024, -.2), (.024, -.2), (.03, .46), (-.03, .46)], x, y, size), stem)
    for mirror in (False, True):
        for t, angle, scale in ((.08, -.55, .85), (.28, -.35, .70)):
            pen.polygon(place(LEAF, x, y + t * size, size * scale, angle, mirror), stem)
            pen.polygon(place(LEAF * [.62, .32] + [.07, 0], x, y + t * size, size * scale, angle, mirror), inner)
        pen.line(place([(.02, .38), (.12, .32), (.20, .22)], x, y, size, 0, mirror), .012 * size, stem)
        pen.circle(*place([(.21, .20)], x, y, size, 0, mirror)[0], .035 * size, petal)
        pen.circle(*place([(.21, .20)], x, y, size, 0, mirror)[0], .014 * size, ink)
        pen.polygon(place(TULIP_SIDE, x, y - .2 * size, size, 0, mirror), petal)
        pen.polygon(place(TULIP_SIDE * .62 + [.035, -.07], x, y - .2 * size, size, 0, mirror), inner)
    pen.polygon(place(PETAL, x, y - .2 * size, size), petal)
    pen.polygon(place(PETAL * .66 + [0, -.05], x, y - .2 * size, size), inner)
    pen.polygon(place(PETAL * .34 + [0, -.09], x, y - .2 * size, size), eye)
    pen.circle(x, y - .2 * size, .045 * size, ink)


def rosette(pen, x, y, size, outer, middle, inner, ink):
    for k in range(8):
        pen.polygon(place(PETAL, x, y, size * 1.05, k * math.pi / 4), outer)
    for k in range(8):
        pen.polygon(place(PETAL * .68, x, y, size, k * math.pi / 4 + math.pi / 8), middle)
    pen.circle(x, y, .16 * size, inner)
    for k in range(10):
        a = k * math.pi / 5
        pen.circle(x + math.cos(a) * .105 * size, y + math.sin(a) * .105 * size, .022 * size, ink)
    pen.circle(x, y, .05 * size, ink)


def folk_cut(rng):
    oxblood, mustard, forest, bone, ink, teal = rgb('5A2329 CF9A35 2F4C37 E5D7B4 1C1719 2E6566')
    pen = Pen(oxblood)
    # A checkerboard of two tulip sprigs and two rosettes; small rosettes and leaf crosses between them.
    half = W / 2
    for k, (x, y) in enumerate(((half / 2, half / 2), (3 * half / 2, 3 * half / 2))):
        tulip(pen, x, y + 30, 360, (forest, teal)[k], mustard, bone, (teal, forest)[k], ink)
    for k, (x, y) in enumerate(((3 * half / 2, half / 2), (half / 2, 3 * half / 2))):
        rosette(pen, x, y, 214, (teal, forest)[k], mustard, bone, ink)
    for k, (x, y) in enumerate(((half, half / 2), (half / 2, half), (3 * half / 2, half), (half, 3 * half / 2))):
        rosette(pen, x, y, 64, mustard, (forest, teal)[k % 2], bone, ink)
    for x, y in ((0, 0), (half, 0), (0, half), (half, half)):
        for k in range(4):
            a = k * math.pi / 2 + math.pi / 4
            pen.polygon(place(LEAF, x, y, 150, a), forest if k % 2 else teal)
        for k in range(4):
            a = k * math.pi / 2
            pen.circle(x + math.cos(a) * 34, y + math.sin(a) * 34, 13, bone if k % 2 else mustard)
        pen.circle(x, y, 10, ink)
    return pen.finish()


# --- Leadlight --------------------------------------------------------------------------------
def leadlight(rng):
    glass = rgb('8A2433 26468A C58A2E 22684A 2B7D84 5D5A66 C8C0A4 6A3456')
    weights = np.array([.16, .17, .15, .15, .11, .10, .08, .08])
    lead = np.array(rgb('15161A')[0], dtype=np.float64)
    points = rng.random((44, 2))
    # A few rounds of periodic Lloyd relaxation give even, stained-glass-sized panes.
    grid = np.stack([X[::4, ::4].ravel(), Y[::4, ::4].ravel()], axis=1)
    for _ in range(4):
        _, owner = cKDTree(points, boxsize=1).query(grid)
        for i in range(len(points)):
            mine = grid[owner == i]
            if len(mine):
                offset = (mine - points[i] + .5) % 1 - .5
                points[i] = (points[i] + offset.mean(axis=0)) % 1
    big = np.mgrid[:S, :S].astype(np.float64) / S
    pixels = np.stack([big[1].ravel(), big[0].ravel()], axis=1)
    dist, near = cKDTree(points, boxsize=1).query(pixels, k=2)
    delta = (points[near[:, 1]] - points[near[:, 0]] + .5) % 1 - .5
    to_edge = (dist[:, 1] ** 2 - dist[:, 0] ** 2) / (2 * np.linalg.norm(delta, axis=1))
    # Neighbouring panes never share a colour.
    edges = to_edge < 2 / S
    neighbours = {i: set() for i in range(len(points))}
    for a, b in zip(near[edges, 0], near[edges, 1]):
        neighbours[a].add(b)
        neighbours[b].add(a)
    colour = {}
    for i in rng.permutation(len(points)):
        allowed = np.array([k not in {colour.get(j) for j in neighbours[i]} for k in range(len(glass))])
        w = weights * allowed
        colour[i] = int(rng.choice(len(glass), p=w / w.sum()))
    panes = np.asarray(glass, dtype=np.float64)[[colour[i] for i in range(len(points))]]
    tone = rng.uniform(-10, 10, len(points))
    image = panes[near[:, 0]] + tone[near[:, 0], None]
    # Hand-made glass: seeds and streaks of thicker colour within each pane.
    streak = (field(rng, 7, 5, S) * .6 + field(rng, 23, 17, S) * .4).ravel()
    image = image * (1 + .10 * streak[:, None])
    width = 4.6 / W
    t = np.clip((to_edge - width) * S / 1.5, 0, 1)[:, None]
    image = lead * (1 - t) + image * t
    return reduce(np.clip(image, 0, 255).astype(np.uint8).reshape(S, S, 3))


# --- Mutagen ------------------------------------------------------------------------------------
def mutagen(rng):
    void, halo, acid, core = rgb('2D2245 141019 8DAA34 CDD97A')
    n = 96
    u = np.ones((n, n))
    v = np.zeros((n, n))
    for _ in range(14):
        cx, cy = rng.integers(0, n, 2)
        r = int(rng.integers(2, 5))
        ys, xs = np.ogrid[:n, :n]
        blob = ((xs - cx + n // 2) % n - n // 2) ** 2 + ((ys - cy + n // 2) % n - n // 2) ** 2 <= r * r
        u[blob], v[blob] = .5, .25
    v += rng.uniform(0, .02, (n, n))
    du, dv, feed, kill = .16, .08, .042, .0615
    lap = lambda a: np.roll(a, 1, 0) + np.roll(a, -1, 0) + np.roll(a, 1, 1) + np.roll(a, -1, 1) - 4 * a
    for _ in range(14000):
        uvv = u * v * v
        u += du * lap(u) - uvv + feed * (1 - u)
        v += dv * lap(v) + uvv - (feed + kill) * v
    y, x = np.mgrid[:S, :S] / S
    value = map_coordinates(v, [y * n - .5, x * n - .5], order=3, mode='grid-wrap')
    value = (value - value.min()) / (value.max() - value.min())
    colours = np.asarray([void, halo, acid, core], dtype=np.uint8)
    return reduce(colours[np.digitize(value, (.30, .42, .74))])


# --- Sunflowers ---------------------------------------------------------------------------------
SUN_PETAL = chaikin([(0, 0), (.18, -.12), (.55, -.15), (.88, -.09), (1, 0), (.88, .09), (.55, .15), (.18, .12)])
SUN_BRACT = chaikin([(0, -.16), (.55, -.10), (1, 0), (.55, .10), (0, .16)], 2)


def slant(points, x, y, tilt, angle):
    """Points about (x, y) foreshortened to `tilt` along `angle`: a flower head turned away."""
    c, s = math.cos(angle), math.sin(angle)
    turn = np.array([[c, -s], [s, c]])
    local = (np.asarray(points, dtype=np.float64) - [x, y]) @ turn
    return local * [tilt, 1] @ turn.T + [x, y]


def disc(x, y, r, segments=40):
    a = np.linspace(0, 2 * math.pi, segments, endpoint=False)
    return np.stack([x + r * np.cos(a), y + r * np.sin(a)], 1)


def petals(pen, rng, x, y, inner, outer, count, offset, width, colour, base, edge, view):
    """A ring of petals from radius `inner` to about `outer`, each with a darker base and a thin
    dark edge, so that the head keeps its outline at a distance."""
    for k in range(count):
        a = offset + 2 * math.pi * k / count + rng.uniform(-.08, .08)
        length = (outer - inner) * rng.uniform(.9, 1.05)
        start = np.array([x, y]) + inner * np.array([math.cos(a), math.sin(a)])
        w = width * rng.uniform(.88, 1.12)
        rim = 3.2 / length
        pen.polygon(view(place(SUN_PETAL * [1 + rim, w + 2.6 * rim], 0, 0, length, a) + start), edge)
        pen.polygon(view(place(SUN_PETAL * [1, w], 0, 0, length, a) + start), colour)
        pen.polygon(view(place(SUN_PETAL * [.34, w * .9], 0, 0, length, a) + start), base)


def sunflower(pen, rng, x, y, r, tilt, angle, front, back, base, edge):
    """A head facing the viewer: two rings of petals round a dark seed disc whose seeds lie on a
    golden-angle spiral."""
    view = lambda p: slant(p, x, y, tilt, angle)
    rd = r * .40
    ring, florets, ink, seed = rgb('2A190B 8E5410 160E08 2C1D0F')
    count = int(rng.integers(20, 25))
    spin = rng.uniform(0, 2 * math.pi)
    petals(pen, rng, x, y, rd * .80, r, count, spin + math.pi / count, 1.0, back, base, edge, view)
    petals(pen, rng, x, y, rd * .82, r * .9, count, spin, .92, front, back, edge, view)
    pen.polygon(view(disc(x, y, rd * 1.06)), ring)
    pen.polygon(view(disc(x, y, rd * .99)), florets)
    pen.polygon(view(disc(x, y, rd * .88)), ink)
    n = int(.05 * rd * rd)
    golden = math.pi * (3 - math.sqrt(5))
    for k in range(n):
        q = math.sqrt((k + .5) / n) * rd * .82
        a = k * golden
        pen.polygon(view(disc(x + q * math.cos(a), y + q * math.sin(a), rd * .04, 6)), seed)


def sunflower_back(pen, rng, x, y, r, tilt, angle, front, edge):
    """A head turned away: petal tips round a green back of pointed bracts."""
    view = lambda p: slant(p, x, y, tilt, angle)
    bract, back, middle = rgb('34491D 4A6328 263619')
    count = int(rng.integers(18, 23))
    petals(pen, rng, x, y, r * .35, r, count, rng.uniform(0, 7), .85, front, front, edge, view)
    for k in range(count + 4):
        a = 2 * math.pi * k / (count + 4) + rng.uniform(-.1, .1)
        pen.polygon(view(place(SUN_BRACT, x, y, r * .78, a)), bract)
    pen.polygon(view(disc(x, y, r * .44)), back)
    pen.polygon(view(disc(x, y, r * .13)), middle)


def sun_leaf(pen, rng, x, y, angle, length, colour, shade, vein):
    """A broad, serrated, heart-based leaf on a short stalk: its two halves in two shades, a midrib
    and side veins."""
    t = np.linspace(0, 1, 70)
    bend = rng.uniform(-.18, .18)
    d = np.array([math.cos(angle), math.sin(angle)])
    n = np.array([-d[1], d[0]])
    spine = np.array([x, y]) + np.outer(t * length, d) + np.outer(bend * length * t * (1 - t), n)
    teeth = rng.uniform(13, 18)
    saw = 1 - .07 * np.abs((t * teeth) % 1 - .5) * 2
    half = length * .40 / .476 * t ** .35 * (1 - t) ** .9 * saw
    side = lambda s: spine + np.outer(s * half, n)
    pen.polygon(np.vstack([side(1), spine[::-1]]), colour)
    pen.polygon(np.vstack([side(-1), spine[::-1]]), shade)
    pen.line([tuple(p) for p in np.vstack([np.array([x, y]) - d * length * .22, spine[:-6]])], length * .02, vein)
    for k in np.arange(.14, .8, .13):
        i = int(k * (len(t) - 1))
        for s in (1, -1):
            j = min(len(t) - 1, i + 9)
            tip = spine[j] + n * s * half[j] * .82
            pen.line([tuple(spine[i]), tuple(spine[i] + (tip - spine[i]) * .55 + n * s * half[j] * .1), tuple(tip)],
                     length * .008, vein)


def sunflowers(rng):
    shadow = rgb('1A2312 1F2915 243017')
    far = rgb('202B16 253219 2A361B')
    mid = rgb('344520 3B4C22 425224 4A5627')
    stem, stem_dark, edge = rgb('52692A 34461C 4A2A0C')
    # (front petals, back petals, the petals' base): bright gold, lemon and deep amber.
    golds = [rgb('F5B81A DB8C10 B05E0E'), rgb('F8CC2C E2A218 B8700E'), rgb('EFA21A CC7412 A0500C')]
    pen = Pen((0, 0, 0))
    pen.image = Image.fromarray(np.repeat(np.repeat(ground(rng, shadow), SS, 0), SS, 1))
    pen.draw = ImageDraw.Draw(pen.image)
    tone = lambda c, k: tuple(min(255, int(v * k)) for v in c)

    def leaves(count, sizes, colours):
        for _ in range(count):
            c = colours[rng.integers(len(colours))]
            sun_leaf(pen, rng, rng.uniform(0, W), rng.uniform(0, W), rng.uniform(-math.pi, math.pi),
                     rng.uniform(*sizes), c, tone(c, .88), tone(c, 1.08))

    # The heads are the subject: large, of uneven sizes (so that the tile's repeat does not read as
    # a grid), their petals overlapping, spread with the tile's wrap: (outer radius, a face).
    heads, gap = [], lambda a, b: np.hypot(*((np.subtract(a, b) + W / 2) % W - W / 2))
    sizes = ((190, True), (165, True), (146, True), (128, True), (112, True), (98, True), (84, False), (70, False))
    for r, face in sizes:
        spacing, tries = .80, 0
        while True:
            p = rng.uniform(0, W, 2)
            if all(gap(p, q) > (r + rq) * spacing for q, rq, _ in heads):
                heads.append((p, r * rng.uniform(.95, 1.05), face))
                break
            tries += 1
            if tries % 400 == 0:
                spacing -= .03
    leaves(12, (200, 290), far)
    for (x, y), r, _ in heads:
        a = math.pi / 2 + rng.uniform(-.6, .6)
        reach = r * rng.uniform(1.3, 1.9)
        end = (x + math.cos(a) * reach, y + math.sin(a) * reach)
        bow = (x + math.cos(a) * reach * .5 + rng.uniform(-25, 25), y + math.sin(a) * reach * .5)
        path = chaikin([(x, y), bow, end], 3, closed=False)
        pen.line([tuple(p) for p in path], r * .10, stem_dark)
        pen.line([tuple(p) for p in path], r * .06, stem)
    leaves(7, (160, 240), mid)
    for (x, y), r, face in sorted(heads, key=lambda h: h[1]):
        tilt, angle = rng.uniform(.7, 1.0) if face else rng.uniform(.5, .72), rng.uniform(0, math.pi)
        front, back, base = golds[rng.integers(len(golds))]
        if face:
            sunflower(pen, rng, x, y, r, tilt, angle, front, back, base, edge)
        else:
            sunflower_back(pen, rng, x, y, r, tilt, angle, front, edge)
    # A few leaves in front of the heads break their outlines, as a camouflage should.
    leaves(3, (130, 190), mid)
    return pen.finish()


# Items 3185-3190 and 3215; 3195-3202 were eight more drawn tiles, dropped 2026-12-03 (never released).
TILES = {
    'moth-hour': (moth_hour, 610),
    'bracken': (bracken, 620),
    'linocut-pines': (linocut_pines, 630),
    'folk-cut': (folk_cut, 640),
    'leadlight': (leadlight, 650),
    'mutagen': (mutagen, 660),
    'sunflowers': (sunflowers, 670),
}


def finish(pixels, seed):
    """The faint print mottle and weave of initial_art.py, periodic over the tile."""
    rng = np.random.default_rng(seed + 1)
    grain = field(rng, 99, 97) * 2.2 + field(rng, 38, 36) * 1.4 + field(rng, 18, 17) * 1.5
    weave = .40 * np.cos(2 * np.pi * (X * 256 + Y * 128)) + .42 * np.cos(2 * np.pi * Y * 256)
    out = pixels.astype(np.float64) + grain[:, :, None] + weave[:, :, None]
    return Image.fromarray(np.rint(np.clip(out, 0, 255)).astype(np.uint8))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--out', type=Path, default=Path(__file__).resolve().parent / 'motifs')
    parser.add_argument('--only', nargs='*', choices=sorted(TILES))
    args = parser.parse_args()
    args.out.mkdir(parents=True, exist_ok=True)
    for slug, (draw, seed) in TILES.items():
        if args.only and slug not in args.only:
            continue
        finish(draw(np.random.default_rng(seed)), seed).save(args.out / (slug + '.webp'), quality=95, method=6)
        print(slug, flush=True)


if __name__ == '__main__':
    main()
