"""West porch, remnants of the side lights and a votive table by the return aisle."""

from math import cos, dist, hypot, pi, sin, sqrt
from random import Random

from candle import candle, circle, join, old_wax, wick
from offerings import RED, offerings
from wood import cut_uv, grain
from windows import WEST_GLASS_D, west_lancet
from structure import BOARDS, OAK, STONE, YAW, at, timber

IRON = 'tiled/metal/metal_01_burn'
LIME = 'tiled/concrete/concrete_old'
DECK = 'level/chapel/deck'
TRUSS = 'level/chapel/truss'
CAME = 'level/chapel/came'

# In the west lancet, keep the sun rays between the lead strips and
# the planks in front of them. The volumes end at the paving stones.
WEST_SHAFTS = (
    (2.055, 2.685, WEST_GLASS_D, 0.158, 1.719),
    (2.067, 2.292, WEST_GLASS_D, 0.073, 1.536),
)

# Two short offcuts keep the crate off the damp soil. The flat of its
# lid sits 242 mm above the base, just below the raised straps.
CRATE_X, CRATE_D = 1.89, -1.935
CRATE_BASE = 0.062
LID = CRATE_BASE + 0.242
LANTERN_X, LANTERN_D = CRATE_X - 0.229, CRATE_D + 0.044
LANTERN_FLAME = at(LANTERN_X, LID + 0.276, LANTERN_D)


def portal(frame, rng):
    from math import acos

    # The west wall is at -4. All depths increase towards the nave.
    wear = Random(1583)
    rust = 'tiled/metal/metal_rust'
    rope = 'flora/bark_roots_static'

    def relief(poly, back, front, material, *, bevel=0, source=rng):
        # A convex profile extruded towards the aisle. Turn mirrored
        # fittings around before cutting their worn edges.
        (x, y), (a, b), (u, v) = poly[0], poly[1], poly[-1]
        if (a - x) * (v - y) < (b - y) * (u - x):
            poly = poly[::-1]
        offset = (source.random(), source.random())
        base = [at(x, y, back) for x, y in poly]
        edge = [at(x, y, front - bevel) for x, y in poly]
        frame.face(material, base[::-1], offset=offset)
        for i in range(len(poly)):
            frame.face(material, [base[i - 1], base[i], edge[i], edge[i - 1]], offset=offset)
        if bevel:
            cx, cy = (sum(axis) / len(poly) for axis in zip(*poly))
            cap = [at(x + (cx - x) * 0.13, y + (cy - y) * 0.13, front) for x, y in poly]
            for i in range(len(poly)):
                frame.face(material, [edge[i - 1], edge[i], cap[i], cap[i - 1]], offset=offset)
            edge = cap
        frame.face(material, edge, offset=offset)

    def bar(x, y, u, v, d, width, depth, material):
        if material in (OAK, DECK):
            frame.beam(material, at(x, y, d), at(u, v, d), depth, width, offset=(rng.random(), rng.random()))
            return
        scale = width / (2 * hypot(u - x, v - y))
        dx, dy = (y - v) * scale, (u - x) * scale
        relief(
            [(x - dx, y - dy), (u - dx, v - dy), (u + dx, v + dy), (x + dx, y + dy)],
            d - depth / 2,
            d + depth / 2,
            material,
        )

    def stone(poly, depth):
        # Clip corners independently. Larger spalls occur on the projecting
        # noses of the stones, where the broken bar knocked against them.
        chipped = []
        for i, (x, y) in enumerate(poly):
            for j in (i - 1, (i + 1) % len(poly)):
                dx, dy = poly[j][0] - x, poly[j][1] - y
                chip = wear.uniform(0.005, 0.021)
                if wear.random() < 0.12:
                    chip += 0.036
                t = min(0.3, chip / hypot(dx, dy))
                chipped.append((x + t * dx, y + t * dy))
        relief(chipped, -3.985, depth, LIME, bevel=wear.uniform(0.011, 0.025))

    def stud(x, y, base, radius, source=wear):
        # Low octagonal heads, with the faces proud of their straps.
        t = wear.random()
        points = [(x + radius * cos(t + i * pi / 4), y + radius * sin(t + i * pi / 4)) for i in range(8)]
        relief(points, base - 0.008, base + radius * 0.63, rust, bevel=radius * 0.31, source=source)

    def pull(x, y, lean):
        # A folded plate, a projecting staple and a forged oval. The two
        # rings hang at slightly different angles on their staples.
        outline = [
            (-0.027, -0.082),
            (0.027, -0.082),
            (0.073, -0.033),
            (0.069, 0.067),
            (0, 0.115),
            (-0.069, 0.067),
            (-0.073, -0.033),
        ]
        relief([(x + a, y + b) for a, b in outline], -3.94, -3.87, IRON, bevel=0.009)
        for sign in (-1, 1):
            stud(x + sign * 0.046, y + 0.05, -3.87, 0.011)
        stud(x, y, -3.87, 0.041)
        frame.beam(IRON, at(x, y, -3.87), at(x, y, -3.791), 0.035, 0.052)
        stud(x, y, -3.792, 0.029)

        # A forged hoop thickens towards the grip. Map the iron in a
        # single run around the oval, with its seam inside the staple.
        count = 24
        thickness = [rng.uniform(0.012, 0.014) for _ in range(count)]

        def section(k):
            t = pi / 2 + k * 2 * pi / count
            gauge = thickness[k % count] - 0.0025 * sin(t)
            ring = []
            for i in range(8):
                r = gauge * cos(i * pi / 4)
                dy = (0.095 + r) * sin(t) - 0.117
                ring.append(
                    at(
                        x + (0.086 + r) * cos(t) + lean * dy,
                        y + dy,
                        -3.818 - 0.19 * dy + gauge * sin(i * pi / 4),
                    )
                )
            return ring

        last = section(0)
        for k in range(count):
            new = section(k + 1)
            for j in range(8):
                u, v = k / count, j * 0.018
                w, z = (k + 1) / count, v + 0.018
                frame.face(
                    IRON,
                    [last[j - 1], new[j - 1], new[j], last[j]],
                    uv=[(u, v), (w, v), (w, z), (u, z)],
                )
            last = new

    def turned(x, d, material, profile):
        # Sweep the joints along the shaft, keeping each flute on the
        # same strip of texture through its base, neck and collars.
        def section(y, r):
            return [at(x + r * cos(i * pi / 6), y, d + r * sin(i * pi / 6)) for i in range(12)]

        u = 0.5 + 0.3 * sin(28 * x)
        v = profile[0][0] / 1.48
        mean_radius = sum(r for _, r in profile) / len(profile)
        step = 2 * pi * mean_radius / (12 * 1.48)
        ring = section(*profile[0])
        frame.face(material, ring, tile=1.48, offset=(u, v))
        for (last_y, last_r), (y, r) in zip(profile, profile[1:]):
            previous = ring
            ring = section(y, r)
            w = v + hypot(y - last_y, r - last_r) / 1.48
            for j in range(12):
                t = u + j * step
                frame.face(
                    material,
                    [previous[j - 1], ring[j - 1], ring[j], previous[j]],
                    uv=[(t, v), (t, w), (t + step, w), (t + step, v)],
                )
            v = w
        frame.face(material, ring[::-1], tile=1.48, offset=(u, v))

    def hinge(side, y):
        # Iron straps forged to a leaf-shaped tip. A rolled hinge is
        # clamped between the two collars of a pintle sunk in the jamb.
        outline = [(0.925, -0.059), (0.925, 0.059), (0.376, 0.029), (0.22, 0), (0.376, -0.029)]
        relief([(x * side, y + h) for x, h in outline], -3.94, -3.872, IRON, bevel=0.006)
        for sign in (-1, 1):
            wing = [(0.485, 0.015), (0.409, 0.057), (0.308, 0.087), (0.372, 0.021)]
            relief([(x * side, y + h * sign) for x, h in wing], -3.93, -3.877, IRON, bevel=0.004)
        for x in (0.42, 0.61, 0.818):
            stud(side * x, y, -3.872, 0.018, rng)
        x = side * 0.909
        turned(
            x,
            -3.867,
            rust,
            [
                (y - 0.123, 0.023),
                (y - 0.109, 0.046),
                (y - 0.08, 0.046),
                (y - 0.073, 0.034),
                (y + 0.073, 0.034),
                (y + 0.08, 0.046),
                (y + 0.109, 0.046),
                (y + 0.123, 0.023),
            ],
        )
        frame.beam(IRON, at(x, y - 0.108, -3.867), at(1.006 * side, y - 0.108, -3.867), 0.041)

    # Two circular arcs meet at the apex. Trace the same profile on both
    # faces of each voussoir and on the cut ends of the door planks.
    def crown(u):
        return 2.03 + sqrt(max(0, 1.24**2 - (abs(u) + 0.3) ** 2))

    def plank(x, u, start):
        # The edge of each leaf stands slightly proud of its neighbour.
        # Follow the sawn board around its bevel, leaving the cut ends dark.
        d = rng.uniform(-3.925, -3.91)
        tilt = wear.uniform(-0.004, 0.004)
        corners = [
            (x, -3.985),
            (x, d - 0.008),
            (x + 0.005, d - tilt),
            (u - 0.005, d + tilt),
            (u, d - 0.008),
            (u, -3.985),
        ]
        bottom = [at(a, 0.14, b) for a, b in corners]
        # Keep the water stain at the sill. The short outside boards can
        # use almost the full height of their strip without repeating it.
        repeat = max(2.56, (max(crown(u), crown(x)) - 0.14) / 0.974)
        slope = (crown(u) - crown(x)) / (u - x)
        top = [at(a, crown(x) + (a - x) * slope, b) for a, b in corners]
        offset = rng.random(), rng.random()
        frame.face(CAME, bottom[::-1], offset=offset)
        # Chamfers on the sloping head follow the chord of each plank.
        frame.face(CAME, top, offset=offset)
        for i in range(6):
            edge = [bottom[i - 1], bottom[i], top[i], top[i - 1]]
            if i == 0:
                frame.face(CAME, edge)
                continue
            width = hypot(corners[i][0] - corners[i - 1][0], corners[i][1] - corners[i - 1][1]) / repeat
            if i == 1:
                a, b = start + width, start
            elif i == 5:
                a, b = start, start - width
            else:
                a, b = start, start + width
                start = b
            frame.face(
                BOARDS,
                edge,
                uv=[
                    (a, 0.992),
                    (b, 0.992),
                    (b, 0.992 - (top[i][1] - 0.14) / repeat),
                    (a, 0.992 - (top[i - 1][1] - 0.14) / repeat),
                ],
            )

    # The leaves were assembled from slightly mismatched cuts.
    seams = (0.006, 0.107, 0.192, 0.299, 0.383, 0.478, 0.575, 0.657, 0.763, 0.853, 0.946)

    # On wood_planks_02 the grain runs vertically, with the wet ends
    # at V=1. Cut two narrow leaves out of wider runs and stay inside
    # the split lines, leaving room for the bevels on both edges.
    starts = (
        (0.008, 0.075),
        (0.115, 0.164),
        (0.202, 0.255),
        (0.294, 0.351),
        (0.406, 0.494),
        (0.547, 0.596),
        (0.652, 0.687),
        (0.731, 0.790),
        (0.844, 0.881),
        (0.930, 0.955),
    )

    # Equal angular cuts avoid long, stretched blocks at the springing.
    # All three profiles meet the same centre line at the crown.
    def arch(side, radius, t):
        angle = acos(0.30 / radius) * t
        return side * (radius * cos(angle) - 0.30), 2.03 + radius * sin(angle)

    for side in (-1, 1):
        for i, (left, right) in enumerate(starts):
            x = side * (seams[i] + 0.002)
            u = side * (seams[i + 1] - 0.002)
            start = left if side < 0 else right
            plank(min(x, u), max(x, u), start)
        # Recessed mortar bed behind the worn jamb courses and arch.
        frame.beam(STONE, at(side * 1.092, 0.11, -3.84), at(side * 1.092, 2.035, -3.84), 0.255, 0.23)
        joints = [0.107] + [0.11 + 0.24 * i + wear.uniform(-0.027, 0.027) for i in range(1, 8)] + [2.036]
        for lo, hi in zip(joints, joints[1:]):
            a = side * wear.uniform(0.934, 0.947)
            b = side * wear.uniform(1.206, 1.246)
            stone(
                [(a, lo + 0.005), (b, lo + 0.005), (b, hi - 0.005), (a, hi - 0.005)],
                -3.82 + rng.uniform(0.14, 0.165),
            )
        for y, h, width in [(0.23, 0.25, 0.4), (0.4, 0.065, 0.36), (1.91, 0.07, 0.34), (2, 0.115, 0.44)]:
            x = side * 1.08
            bar(x - width / 2, y, x + width / 2, y, -3.8, h, width, LIME)
        for y, h, w in [
            (0.344, 0.03, 0.43),
            (0.449, 0.035, 0.325),
            (1.858, 0.043, 0.314),
            (2.051, 0.036, 0.464),
        ]:
            frame.beam(
                LIME,
                at(x - w / 2, y, -3.8),
                at(x + w / 2, y, -3.8),
                w,
                h,
                offset=(wear.random(), wear.random()),
            )

        def block(a, b):
            return [arch(side, 1.24, a), arch(side, 1.24, b), arch(side, 1.54, b), arch(side, 1.54, a)]

        joints = [0] + [(i + wear.uniform(-0.12, 0.12)) / 10 for i in range(1, 10)] + [1]
        for lo, hi in zip(joints, joints[1:]):
            relief(block(lo, hi), -3.99, -3.776, STONE, source=wear)
            stone(block(lo + 0.002, hi - 0.002), -3.655 + rng.uniform(-0.017, 0.015))
            bar(*arch(side, 1.548, lo), *arch(side, 1.548, hi), -3.68, 0.071, 0.151, LIME)

        # A heavy meeting stile on each leaf and short braces fitted
        # between the upper rails where the old boarding came apart.
        for y in (0.54, 1.77):
            hinge(side, y)
        pull(side * 0.154, 1.324, 0.11 if side > 0 else -0.035)
        timber(frame, wear, (side * 0.039, 0.181, -3.893), (side * 0.039, 3.187, -3.893), 0.068, 0.077, TRUSS)
        for y in (0.202, 1.64, 2.772):
            stud(side * 0.039, y, -3.855, 0.013)
        for y, width, dy in [(2.07, 0.838, 0.013), (2.662, 0.706, -0.009)]:
            start, end = 0.062 * side, width * side
            timber(frame, wear, (start, y, -3.894), (end, y + side * dy, -3.894), 0.069, 0.108, DECK)
            for x in (0.095, width - 0.054):
                stud(side * x, y + x * side * dy / width, -3.86, 0.014)
        # Short diagonal shoulder brace in each leaf.
        timber(frame, wear, (side * 0.695, 2.109, -3.891), (side * 0.149, 2.625, -3.891), 0.063, 0.088, TRUSS)

        west_lancet(frame, rng, side)
        if side > 0:
            x = 1.985
            for y, dy in [(1.57, 0.22), (1.96, -0.07), (2.31, 0.14)]:
                bar(x - 0.38, y, x + 0.49, y + dy, -3.739, 0.139, 0.052, DECK)

    # A slipped barricade caught against the left jamb. The other
    # brace still rests on the iron cradles on the jambs.
    bar(-1.06, 0.93, 1.12, 0.81, -3.637, 0.158, 0.103, OAK)
    bar(-1.17, 0.72, 0.86, 0.21, -3.68, 0.126, 0.085, DECK)
    shoes = [(-1, 0.93), (1, 0.82)]
    for x, y in shoes:
        bar(x - 0.034, y - 0.09, x + 0.034, y - 0.09, -3.657, 0.052, 0.22, IRON)
        bar(x - 0.034, y - 0.006, x + 0.034, y - 0.006, -3.567, 0.19, 0.045, IRON)

    # The unmarked key stands proud of both ribs. One corner has
    # sheared off; the remaining steps follow the cut of the arch.
    stone(
        [(-0.081, 3.185), (0.066, 3.185), (0.11, 3.223), (0.155, 3.544), (-0.095, 3.568), (-0.155, 3.50)],
        -3.552,
    )
    bar(-0.145, 3.521, 0.156, 3.526, -3.584, 0.049, 0.096, LIME)
    bar(-0.108, 3.234, 0.095, 3.23, -3.574, 0.036, 0.076, LIME)

    for side in (-1, 1):
        x = side * 1.035
        bar(x, 0.407, x, 1.906, -3.674, 0.071, 0.074, LIME)
        for i in range(10):
            bar(*arch(side, 1.321, i / 10), *arch(side, 1.321, (i + 1) / 10), -3.651, 0.054, 0.108, LIME)
        # Engaged shafts with a tapered foot, paired collars and a narrow
        # fillet running up behind the barricade's iron rests.
        turned(
            x,
            -3.667,
            LIME,
            [
                (0.401, 0.09),
                (0.474, 0.09),
                (0.512, 0.074),
                (0.533, 0.072),
                (0.545, 0.056),
                (1.763, 0.056),
                (1.78, 0.072),
                (1.819, 0.072),
                (1.851, 0.09),
                (1.896, 0.09),
            ],
        )

    # Bind the lower bar with cord over a pair of riveted repair plates.
    # Each turn of the lashing follows the rake of the wood.
    for x in (-0.691, 0.65):
        tilt = -0.51 / 2.03
        y = 0.72 + (x + 1.17) * tilt
        timber(
            frame,
            wear,
            (x - 0.103, y - 0.103 * tilt, -3.632),
            (x + 0.103, y + 0.103 * tilt, -3.632),
            0.018,
            0.072,
            rust,
        )
        for k in (-1, 1):
            stud(x + 0.073 * k, y + 0.073 * k * tilt, -3.623, 0.016)
        for k in range(-2, 3):
            u = x + 0.018 * k
            v = 0.72 + (u + 1.17) * tilt
            lean = 0.019 + wear.uniform(-0.005, 0.008)
            loop = [
                (u - lean, v - 0.068, -3.73),
                (u - lean, v - 0.068, -3.609),
                (u + lean, v + 0.068, -3.609),
                (u + lean, v + 0.068, -3.73),
            ]
            for j, p in enumerate(loop):
                timber(frame, wear, loop[j - 1], p, 0.016, 0.016, rope)

    patch = Random(247)
    for x, y in shoes:
        # Fold the iron back over the top of the timber. Both shoes
        # are pinned through, but only one still has its second nail.
        timber(frame, patch, (x, y + 0.079, -3.56), (x, y + 0.089, -3.709), 0.061, 0.018, rust)
        stud(x, y - 0.038, -3.545, 0.017, patch)
        if x < 0:
            stud(x, y + 0.045, -3.545, 0.013, patch)

    # The upper bar is salvaged from a split rafter. A scarf of scrap
    # iron bridges the check. The grain opens out from the nail heads.
    def bar_face(x, h):
        return x, 0.93 - 0.12 * (x + 1.06) / 2.18 + h

    for a, b, h in [(-0.787, -0.231, -0.026), (0.735, 1.116, 0.028)]:
        split = [
            bar_face(a, h),
            bar_face(a + 0.084, h - 0.009),
            bar_face(b - 0.067, h - 0.006),
            bar_face(b, h),
            bar_face(a + 0.094, h + 0.006),
        ]
        relief(split, -3.589, -3.584, CAME, source=patch)
    for x, h in [(-0.67, -0.02), (-0.389, -0.024), (0.831, 0.029)]:
        lean = patch.uniform(-0.013, 0.013)
        plate = [
            bar_face(x - 0.026 - lean, h - 0.044),
            bar_face(x + 0.024 - lean, h - 0.034),
            bar_face(x + 0.013 + lean, h + 0.044),
            bar_face(x - 0.031 + lean, h + 0.033),
        ]
        relief(plate, -3.59, -3.578, rust, bevel=0.004, source=patch)
        for k in (-1, 1):
            stud(*bar_face(x + (lean * 0.5 - 0.005) * k, h + k * 0.02), -3.578, 0.009, patch)


def side_chapel(frame, visual, rng):
    # A small wooden wayside shrine on the long blank stretch of the
    # south return. The sides of the hood follow the west lancet profile.
    d = 0.25
    for i in range(-4, 5):
        v = d + i * 0.105
        timber(frame, rng, (3.646, 1.01, v), (3.646, 2.60 - 0.079 * abs(i), v), 0.104, 0.104, TRUSS)
    for side in (-1, 1):
        v = d + side * 0.473
        timber(frame, rng, (3.56, 0.94, v), (3.56, 2.29, v), 0.112)
        timber(frame, rng, (3.53, 2.18, v + side * 0.11), (3.53, 2.67, d), 0.27, 0.087, DECK)
        timber(frame, rng, (3.409, 2.21, v + side * 0.11), (3.409, 2.7, d), 0.055, 0.052)
        timber(frame, rng, (3.64, 0.58, v), (3.64, 1, v), 0.132)
        timber(frame, rng, (3.64, 0.59, v), (3.35, 0.968, v), 0.088)
        timber(frame, rng, (3.56, 2.2, v - 0.087), (3.56, 2.2, v + 0.087), 0.16, 0.057, LIME)
    # Chip-cut lozenges on the two bargeboards. Share a run of grain
    # across the raised edges and the four sloping knife cuts.
    length = hypot(0.583, 0.49)
    for sign in (-1, 1):
        low, high, scale = grain(TRUSS, 4 + sign, 0.041)

        def chip(face):
            corners, uv = [], []
            for t, h, depth in face[::sign]:
                height = 2.7 - 0.49 * t + 0.583 * h / length
                z = d + sign * (0.583 * t + 0.49 * h / length)
                corners.append(at(3.3815 - depth, height, z))
                uv.append((0.2 + t * length / scale, (low + high) / 2 + h / scale))
            frame.face(TRUSS, corners, uv=uv)

        for i in range(8):
            t = 0.115 + i * 0.109
            if sign < 0 and i == 6:
                continue
            tip = (t, 0, 0.001)
            outline = [(t - 0.046, 0, 0.004), (t, -0.019, 0.005), (t + 0.046, 0, 0.004), (t, 0.019, 0.005)]
            foot = [
                (t - 0.054, 0, -0.0004),
                (t, -0.025, -0.0004),
                (t + 0.054, 0, -0.0004),
                (t, 0.025, -0.0004),
            ]
            for j in range(4):
                chip([tip, outline[j - 1], outline[j]])
                chip([foot[j - 1], foot[j], outline[j]])
                chip([foot[j - 1], outline[j], outline[j - 1]])

    # A weather cap spans the open mitre of the hood. The jambs are
    # shouldered into their feet and pegged through the narrow fillets.
    carving = Random(68)
    timber(frame, carving, (3.364, 2.691, d), (3.689, 2.691, d), 0.088, 0.072, TRUSS)
    timber(frame, carving, (3.537, 2.492, d), (3.625, 2.492, d), 0.061, 0.062, DECK)
    for sign in (-1, 1):
        z = d + sign * 0.473
        for y, h, width in ((1.119, 0.153, 0.139), (1.216, 0.041, 0.153), (2.136, 0.048, 0.147)):
            timber(frame, carving, (3.56, y - h / 2, z), (3.56, y + h / 2, z), width, width, TRUSS)
        for y in (1.133, 2.136):
            timber(frame, carving, (3.55, y, z), (3.46, y, z), 0.031, 0.027, DECK)

    # A bundle of switches hung from one peg, bound with a remnant
    # of the red cloth from the harvest hoop.
    z = d + 0.473
    for i in range(-2, 3):
        q = z + i * 0.021
        y = carving.uniform(1.67, 1.86)
        tip = (3.466, y, q)
        timber(frame, carving, (3.472, 2.14, z), tip, 0.009, wood=TRUSS)
        timber(frame, carving, tip, (3.452, y - 0.092, q + 0.026), 0.006, wood=OAK)
    for y, dy in ((2.094, 0.007), (2.065, -0.006)):
        timber(
            frame,
            carving,
            (3.462, y, z - 0.022),
            (3.462, y + dy, z + 0.025),
            0.022,
            0.018,
            RED,
        )

    # The Settlers have extended the shelf for a small carving. Keep
    # the outer candles clear of the round foot and the timber backing.
    # Four fitted boards keep the grain at the scale of the jambs.
    # Place the seams clear of the candle feet. The reclaimed ends
    # are staggered behind the strip of iron across the front.
    cuts = (3.045, 3.199, 3.367, 3.53, 3.695)
    for i, (a, b) in enumerate(zip(cuts, cuts[1:])):
        center = (a + b) / 2
        start = (center, 0.976, d - carving.uniform(0.602, 0.627))
        end = (center, 0.976, d + carving.uniform(0.602, 0.627))
        timber(frame, rng if i == 0 else carving, start, end, b - a - 0.003, 0.09)
    timber(frame, rng, (3.065, 0.954, d - 0.63), (3.065, 0.954, d + 0.63), 0.072, 0.05, IRON)
    visual('level/05/totem_wooden', at(3.342, 1.019, d), 0.131, 2.08)
    for side in (-1, 1):
        v = d + side * 0.454
        timber(frame, rng, (3.61, 0.48, v), (3.128, 0.942, v), 0.093)

    # Leave the carving in shadow between two small, uneven pools of wax.
    for x, offset, height, lit in [
        (3.133, -0.39, 0.041, False),
        (3.241, -0.427, 0.123, True),
        (3.292, -0.321, 0.065, False),
        (3.165, 0.366, 0.091, True),
        (3.258, 0.448, 0.039, False),
    ]:
        candle(frame, rng, x, d + offset, 1.021, height, lit)

    # Worn studs still hold the narrow inner moulding.
    for sign in (-1, 1):
        a = d + sign * 0.381
        timber(frame, rng, (3.575, 1.014, a), (3.575, 2.17, a), 0.054)
        timber(frame, rng, (3.575, 2.151, a), (3.575, 2.49, d), 0.054)
        for h in (1.1, 1.52, 2.133):
            timber(frame, rng, (3.563, h, a), (3.517, h, a), 0.026, 0.026, LIME)

    # The foot of a shattered screen rests against the wall below the hood.
    for i, h in enumerate([0.82, 1.1, 0.38, 0.42, 0.71, 0.96]):
        v = -1.52 + i * 0.18
        timber(frame, rng, (3.37, -0.025, v), (3.37 + 0.29 * h, h, v), 0.16, 0.063, DECK)
    for y in (0.16, 0.32):
        timber(frame, rng, (3.31 + 0.29 * y, y, -1.69), (3.31 + 0.29 * y, y, -0.436), 0.069, 0.093)
    timber(frame, rng, (3.29, 0.17, -1.59), (3.51, 0.91, -0.61), 0.087, 0.052)


def shrine(frame, rng):
    # A stone plinth with a handful of votives. Most have burnt down.
    x, d = -1.96, -3.27
    # Cut the coping from dressed stone. A chipped corner exposes
    # the bevel and the overhanging lip casts a shadow on the neck.
    tools = Random(606)
    for y, width, h, depth in [
        (0.09, 0.92, 0.2, 0.66),
        (0.21, 0.78, 0.08, 0.51),
        (0.43, 0.6, 0.42, 0.4),
        (0.665, 0.76, 0.11, 0.5),
        (0.756, 1.01, 0.102, 0.62),
    ]:
        u, v = rng.random(), rng.randrange(5) * 0.123
        a, b = width / 2, depth / 2
        p, q, r, s = (tools.uniform(0.009, 0.037) for _ in range(4))
        if width > 1:
            q = 0.116
        outline = [
            (-a + p, -b),
            (-a, -b + p),
            (-a, b - q),
            (-a + q, b),
            (a - r, b),
            (a, b - r),
            (a, -b + s),
            (a - s, -b),
        ]

        # Wrap a continuous strip of stone around each course, leaving
        # the only seam at the back. The top stays flat under the wax.
        def rim(inset, rise):
            return [at(x + dx * (1 - inset / a), y + rise, d + dz * (1 - inset / b)) for dx, dz in outline]

        half = h / 2
        last = rim(0.019, -half)
        frame.face(LIME, last[::-1], tile=1.65, offset=(u, v))
        for inset, rise in ((0, -half + 0.021), (0, half - 0.012), (0.012, half)):
            row = rim(inset, rise)
            start = u
            t = v + dist(row[0], last[0]) / 1.65
            for i, (dx, dz) in enumerate(outline):
                end = start + hypot(dx - outline[i - 1][0], dz - outline[i - 1][1]) / 1.65
                frame.face(
                    LIME,
                    [last[i - 1], last[i], row[i], row[i - 1]],
                    uv=[(start, v), (end, v), (end, t), (start, t)],
                )
                start = end
            last = row
            v = t
        frame.face(LIME, last, tile=1.65, offset=(u, v))

    # The tallest taper is set into a bent jam-tin lid to catch the
    # molten wax. The rolled edge is crushed flat on the aisle side.
    def lid(r, rise):
        points = []
        for i in range(24):
            t = i * pi / 12
            dent = (0.5 + 0.5 * sin(t + 0.66)) ** 16 if rise > 0.001 else 0
            u = r * (1 - 0.105 * dent)
            points.append(
                at(x + 0.257 + u * cos(t), 0.807 + rise * (1 - dent * 0.72), d + 0.002 + u * sin(t))
            )
        return points

    last = lid(0.048, -0.0005)
    for radius, rise in ((0.052, 0.009), (0.051, 0.011), (0.048, 0.01), (0.044, 0.0007)):
        row = lid(radius, rise)
        join(frame, IRON, last, row)
        last = row
    frame.face(IRON, last[::-1], tile=0.15)

    # Traces of older candles linger on the lip under the two groups.
    for u, v, drift, length in [(-0.116, 0.108, -0.043, 0.073), (0.326, 0.126, 0.025, 0.044)]:
        old_wax(frame, x + u + drift, 0.807, d + 0.31, length, (-drift, v - 0.31))
    for u, v, height, lit in [
        (-0.297, -0.021, 0.053, False),
        (-0.182, -0.063, 0.129, True),
        (-0.216, 0.054, 0.034, False),
        (-0.116, 0.108, 0.078, True),
        (-0.049, -0.092, 0.067, False),
        (0.169, 0.062, 0.038, False),
        (0.257, 0.002, 0.151, True),
        (0.326, 0.126, 0.064, False),
    ]:
        candle(frame, rng, x + u, d + v, 0.807, height, lit)


def split_backrest(frame, rng):
    # The lower board has split up the grain behind the broken arm.
    # Keep one run of timber right across the remaining splinters.
    seed = rng.random()
    strip = rng.randrange(5)
    low, high, repeat = grain(DECK, strip, 0.159)
    slope = 0.364 / 1.59
    run = hypot(1, slope)
    outline = [
        (1.357, 0),
        (1.533, 0),
        (1.56, 0.012),
        (1.595, 0.006),
        (1.607, 0.049),
        (1.645, 0.037),
        (1.682, 0.041),
        (1.763, 0.017),
        (1.776, 0.044),
        (1.868, 0.027),
        (2.12, 0.018),
        (2.258, 0),
        (2.947, 0),
    ]

    def section(x, loss):
        y = 0.456 + (x - 1.357) * slope

        def edge(h, d):
            return at(x - slope * h / run, y + h / run, d)

        h = loss - 0.0795
        return [edge(h, -2.868), edge(h, -2.942), edge(0.0795, -2.942), edge(0.0795, -2.868)]

    uv_end = [cut_uv(strip, s, t) for s, t in [(0.73, 0), (0.27, 0), (0.27, 1), (0.73, 1)]]
    last = section(*outline[0])
    frame.face(OAK, last[::-1], uv=uv_end[::-1])
    for (a, lo), (b, hi) in zip(outline, outline[1:]):
        row = section(b, hi)
        u, v = (seed + (x - 1.357) * run / repeat for x in (a, b))
        for i in range(4):
            face = [last[i - 1], last[i], row[i], row[i - 1]]
            if i in (0, 2):
                start, stop = low + lo / repeat, low + hi / repeat
                uv = [(u, high), (u, start), (v, stop), (v, high)]
                frame.face(DECK, face, uv=uv if i == 0 else [uv[1], uv[0], uv[3], uv[2]])
            else:
                wood = OAK if i == 1 else DECK
                p, q, scale = grain(wood, strip, 0.074)
                x, z = (seed + (t - 1.357) * run / scale for t in (a, b))
                frame.face(wood, face, uv=[(x, p), (x, q), (z, q), (z, p)])
        last = row
    frame.face(OAK, last, uv=uv_end)


def pew(frame, rng):
    # The aisle end sheared just below the seat. The stub of that
    # trestle is buried in the earth. The other still has its moulded boot.
    for d, material in [(-2.87, OAK), (-2.71, DECK), (-2.55, DECK)]:
        timber(frame, rng, (1.33, 0.16, d), (2.99, 0.54, d), 0.154, 0.075, material)
    for x in (1.426, 2.91):
        y = 0.16 + (x - 1.33) * 0.38 / 1.66
        timber(frame, rng, (x, 0.021, -3.04), (x, 0.021, -2.36), 0.197, 0.121)
        timber(frame, rng, (x, 0.096, -2.976), (x, 0.096, -2.414), 0.16, 0.071, DECK)
        timber(frame, rng, (x, 0.03, -2.91), (x, y + 0.588, -2.986), 0.112)
        timber(frame, rng, (x, 0.046, -2.508), (x, y + 0.263, -2.508), 0.122)
        timber(frame, rng, (x, 0.04, -2.69), (x, y - 0.04, -2.69), 0.103, 0.312, DECK)
        timber(frame, rng, (x, y - 0.072, -3.01), (x, y - 0.072, -2.418), 0.13, 0.098)
        timber(frame, rng, (x, y + 0.235, -2.97), (x, y + 0.235, -2.39), 0.142, 0.075, DECK)
        for v, h in [(-2.986, 0.56), (-2.508, 0.19)]:
            timber(frame, rng, (x, y + h - 0.035, v), (x, y + h + 0.032, v), 0.142, 0.142)
            timber(frame, rng, (x, y + h + 0.027, v), (x, y + h + 0.062, v), 0.109, 0.109)
        for h in (0.06, 0.19):
            timber(frame, rng, (x, y + h, -2.9), (x, y + h, -2.54), 0.069, 0.141, DECK)
    for h, v in [(0.29, -2.905), (0.459, -2.925)]:
        if h == 0.29:
            split_backrest(frame, rng)
        else:
            timber(frame, rng, (1.357, 0.166 + h, v), (2.947, 0.53 + h, v), 0.074, 0.159, DECK)
        for x, y in [(1.426, 0.182), (2.91, 0.522)]:
            timber(frame, rng, (x, y + h, v), (x, y + h, v + 0.051), 0.031, 0.031, IRON)
    timber(frame, rng, (1.338, 0.718, -2.965), (2.976, 1.093, -2.965), 0.135, 0.069)
    timber(frame, rng, (1.387, 0.089, -2.557), (2.89, 0.433, -2.557), 0.061, 0.124)
    timber(frame, rng, (2.91, 0.108, -2.675), (2.592, 0.365, -2.675), 0.073)


def paving(frame, rng):
    # The procession path and the three treads share the same worn
    # arrises. Sink them into the slope and tilt the loose stones.
    def slab(a, b, d, width, h, tilt, wear):
        half = width * 0.5
        cut = [rng.uniform(0.016, wear) for _ in range(4)]
        outline = [
            (a, -half + cut[0]),
            (a, half - cut[1]),
            (a + cut[1], half),
            (b - cut[2], half),
            (b, half - cut[2]),
            (b, -half + cut[3]),
            (b - cut[3], -half),
            (a + cut[0], -half),
        ]
        # Feet have hollowed the middle of the steps. Sample the front
        # and rear edges separately so the noses can wear faster.
        tread = d < -2.95
        if tread:
            for i in [6, 2]:
                x, z = outline[i]
                length = outline[i + 1][0] - x
                outline[i + 1 : i + 1] = [(x + t * length, z) for t in (0.18, 0.41, 0.53, 0.67, 0.81)]
        roll = rng.uniform(-tilt, tilt)
        pitch = rng.uniform(-tilt, tilt)
        pivot = (a + b) * 0.5

        def ring(amount, drop):
            points = []
            for x, z in outline:
                x = pivot + (x - pivot) * amount
                z *= amount
                y = h + pitch * z + roll * (x - pivot)
                if tread:
                    # A shallow trough and chips on the exposed noses.
                    y -= (0.012 + 0.044 * z) * max(0, 1 - (x + 0.04) ** 2)
                    for u, v, depth in [(-0.74, -3.71, 0.019), (0.53, -3.39, 0.012), (-0.06, -3.07, 0.014)]:
                        if abs(d - v) < 0.02:
                            y -= depth * max(0, 1 - abs(x - u) / 0.14) * max(0, z / half)
                points.append(at(x, max(-0.037, y - drop), d + z))
            return points

        cap = ring(0.94, 0)
        edge = ring(1, 0.015)
        base = [at(x, -0.06, d + z) for x, z in outline]
        # A continuous patch of worn limestone rolls over the bevel.
        # Each step gets its own origin, including the vertical riser.
        u, v = rng.random(), rng.random()

        def slab_uv(sx, sz):
            return [(u + (x - pivot) * sx / 1.54, v + z * sz / 1.54) for x, z in outline]

        # Allow for the slant length of the 15 mm bevel on both axes.
        face = slab_uv(0.94, 0.94)
        lip = slab_uv(0.94 + hypot(0.06, 0.015 / (b - pivot)), 0.94 + hypot(0.06, 0.015 / half))
        if tread:
            center = at(pivot, h - 0.012 * max(0, 1 - (pivot + 0.04) ** 2), d)
            for i, p in enumerate(cap):
                frame.face(LIME, [center, cap[i - 1], p], uv=[(u, v), face[i - 1], face[i]])
        else:
            frame.face(LIME, cap, uv=face)
        for i in range(len(cap)):
            # A taper can rotate the normal map across the diagonal.
            # Give each triangle its own tangent along the worn edge.
            frame.face(LIME, [edge[i - 1], edge[i], cap[i]], uv=[lip[i - 1], lip[i], face[i]])
            frame.face(LIME, [edge[i - 1], cap[i], cap[i - 1]], uv=[lip[i - 1], face[i], face[i - 1]])
            # Unfold the vertical riser perpendicular to its upper edge.
            du, dv = (q - p for p, q in zip(lip[i - 1], lip[i]))
            length = hypot(du, dv)

            def foot(j):
                x, z = lip[j]
                fall = (edge[j][1] - base[j][1]) / (1.54 * length)
                return x - dv * fall, z + du * fall

            frame.face(
                LIME,
                [base[i - 1], base[i], edge[i], edge[i - 1]],
                uv=[foot(i - 1), foot(i), lip[i], lip[i - 1]],
            )

    for i, ends in enumerate(
        [(-1.36, -0.59, 0.48, 1.36), (-1.45, -0.82, -0.1, 0.81, 1.45), (-1.46, -0.39, 0.38, 1.27)]
    ):
        for a, b in zip(ends, ends[1:]):
            slab(a + 0.004, b - 0.004, -3.71 + i * 0.32, 0.316, 0.162 - i * 0.043, 0.008, 0.052)
    for d, ends in [
        (-2.706, [-1.2, -0.55, 0.29, 1.16]),
        (-2.26, [-0.8, -0.12, 0.64]),
        (-1.81, [-1.18, -0.49, 0.26]),
        (-1.4, [0.18, 0.92]),
    ]:
        for a, b in zip(ends, ends[1:]):
            slab(a + 0.02, b - 0.023, d, rng.uniform(0.36, 0.421), rng.uniform(0.003, 0.026), 0.053, 0.16)


def stalls(frame, visual, rng):
    # A row of choir stalls against the south wall. The west end has been
    # stripped for the barricade. Its broken screen lies beside the shrine.
    def board(a, b, w, h=None, wood=OAK):
        timber(frame, rng, a, b, w, h, wood)

    for i in range(4):
        d = 1.77 + i * 0.856
        board((3.556, -0.032, d), (3.556, 2.257, d), 0.128)
        for h in (0.143, 0.743, 1.604, 2.231):
            board((3.555, h - 0.046, d), (3.555, h + 0.046, d), 0.172, 0.163, TRUSS)
        board((3.084, -0.033, d), (3.084, 0.787, d), 0.104)
        board((3.084, 0.705, d), (3.084, 0.781, d), 0.148)
        board((3.032, 0.818, d), (3.57, 0.818, d), 0.128, 0.074)
        board((3.557, 0.161, d), (3.047, 0.161, d), 0.085, 0.102)
        board((3.556, 0.392, d), (3.034, 0.392, d), 0.096, 0.088)
        if i == 3:
            break

        center = d + 0.428
        board((3.523, 2.247, d - 0.064), (3.523, 2.247, d + 0.92), 0.237, 0.075)
        board((3.542, 1.637, d), (3.542, 1.637, d + 0.856), 0.092, 0.061)
        board((3.553, 0.744, d), (3.553, 0.744, d + 0.856), 0.078, 0.105)
        if i:
            for j in range(6):
                v = d + 0.123 + j * 0.122
                board((3.622, 0.434, v), (3.622, 1.658, v), 0.114, 0.114, DECK)
            for x in (3.119, 3.276, 3.433):
                board((x, 0.453, d), (x, 0.453, d + 0.856), 0.152, 0.061, DECK)
        else:
            board((3.448, 0.421, d), (3.39, 0.451, d + 0.856), 0.152, 0.061, DECK)
            board((3.12, 0.027, d + 0.106), (3.23, 0.443, d + 0.883), 0.123, 0.059, DECK)

        # The carved lunettes are open to the stone above the panelling.
        for sign in (-1, 1):
            v = center + 0.375 * sign
            board((3.55, 1.654, v), (3.55, 2.1, center), 0.071)
            board((3.548, 1.69, v), (3.548, 1.845, center + 0.107 * sign), 0.033)
            if i:
                board((3.538, 0.824, v), (3.538, 1.62, center), 0.041)
                board((3.539, 1.578, v), (3.539, 0.82, center), 0.041)
        for j in range(12):
            t = j * pi / 6
            board(
                (3.529, 1.795 + 0.133 * sin(t), center + 0.133 * cos(t)),
                (3.529, 1.795 + 0.133 * sin(t + pi / 6), center + 0.133 * cos(t + pi / 6)),
                0.027,
            )

    for x, d, s in [
        (3.07, 0.42, 0.29),
        (3.36, 0.63, 0.36),
        (3.273, -0.13, 0.33),
        (3.145, 1.67, 0.54),
        (3.38, 1.91, 0.37),
        (3.04, 3.41, 0.4),
        (3.3, 4.27, 0.39),
    ]:
        visual('level/08/moss/papor1_', at(x, -0.035, d), s, rng.random() * 6)
    for x, d, size in [
        (3.15, 0.22, 0.21),
        (3.12, 0.58, 0.13),
        (3.42, 0.51, 0.22),
        (3.19, 1.81, 0.18),
        (3.04, 2.1, 0.12),
    ]:
        visual('flora/rock_02', at(x, -0.091, d), size, rng.random() * 6)


def gallery_repairs(frame, visual, rng):
    # A split ladder left against the gallery wall, with the fallen
    # rungs and offcuts gathered under the stile.
    def point(t, side):
        return (-4.238 - 1.047 * t, -0.04 + 3.638 * t, -0.912 + 0.47 * t + side * 0.282)

    for sign in (-1, 1):
        timber(frame, rng, point(0, sign), point(1, sign), 0.078, 0.069)
    for i in range(11):
        t = 0.073 + i * 0.083
        if i in (0, 3):
            timber(frame, rng, point(t, -1), point(t, 0.01), 0.044, 0.05)
        else:
            timber(frame, rng, point(t, -1.16), point(t, 1.16), 0.048, 0.053)
    for i in range(6):
        d = -1.52 + i * 0.446
        timber(frame, rng, (-4.85, 0.017, d), (-3.89, 0.01, d + rng.uniform(-0.36, 0.41)), 0.13, 0.061, DECK)
        visual(
            'flora/rock_02',
            at(-4.54 + rng.uniform(-0.36, 0.56), -0.095, d),
            rng.uniform(0.11, 0.24),
            rng.random() * 6,
        )
    for d in (-1.68, -1.38, 0.22, 0.93):
        visual('level/08/moss/papor1_', at(-4.37, -0.037, d), rng.uniform(0.38, 0.63), rng.random() * 6)


def oil_lamp(frame, visual):
    x, d = LANTERN_X, LANTERN_D
    visual('props/light/stand_group_oil_lamp', at(x, LID, d))
    # The stock reservoir is clear glass up to the burner. Seat it in
    # a rolled tin foot, with a dark fuel level visible behind the guard.
    last = circle(x, LID, d, 0.073, 16)
    frame.face(IRON, last)
    for y, radius, material in [
        (0.006, 0.081, IRON),
        (0.013, 0.081, IRON),
        (0.018, 0.073, IRON),
        (0.031, 0.072, IRON),
        (0.033, 0.062, IRON),
        (0.079, 0.062, CAME),
    ]:
        row = circle(x, LID + y, d, radius, 16)
        join(frame, material, last, row)
        last = row
    frame.face(CAME, last[::-1])
    for i in range(6):
        a = i * pi / 3 + 0.33
        u, z = x + 0.071 * cos(a), d + 0.071 * sin(a)
        frame.beam(IRON, at(u, LID + 0.023, z), at(u, LID + 0.126, z), 0.008, tile=0.16)
    wick(frame, x, d, LID + 0.237, -0.8, 0.012, 0.067)


def watch_post(frame, visual):
    # The Settlers use a salvaged packing case as a table next to the
    # barricade. Face the receiver into the room, clear of the straps.
    for offset in (-0.168, 0.172):
        z = CRATE_D + offset
        frame.beam(
            DECK,
            at(CRATE_X - 0.597, 0.026, z),
            at(CRATE_X + 0.613, 0.026, z),
            0.135,
            0.072,
            offset=(z, 0.5),
        )
    visual('props/box/military_woodbox', at(CRATE_X, CRATE_BASE, CRATE_D), 1.0, pi - YAW)
    visual('props/electric/radio', at(CRATE_X + 0.101, LID, CRATE_D + 0.029), 1.0, pi - YAW + 0.19)
    oil_lamp(frame, visual)


def west(frame, visual, rng):
    portal(frame, rng)
    shrine(frame, Random(417))
    side_chapel(frame, visual, Random(794))
    offerings(frame)
    watch_post(frame, visual)
    pew(frame, rng)
    paving(frame, Random(994))
    stalls(frame, visual, Random(941))
    gallery_repairs(frame, visual, Random(491))
    for i in range(5):
        d = -2.2 + i * 0.32
        start = rng.uniform(1.34, 2.4)
        if i < 3:
            start = max(start, 2.61)
        timber(
            frame,
            rng,
            (start, 0.019, d),
            (3.53, 0.014, d - rng.uniform(0.08, 0.54)),
            rng.uniform(0.088, 0.18),
            0.065,
            DECK,
        )

    # Water has brought down part of the gallery soffit. One beam still
    # rests against the masonry and the foliage hangs from its old fixings.
    timber(frame, rng, (-4.65, 0.035, -1.72), (-5.315, 2.27, -3.59), 0.186)
    timber(frame, rng, (2.48, 0.025, -1.31), (3.716, 1.96, -2.3), 0.163)
    for side in (-1, 1):
        for i in range(12):
            u, d = side * rng.uniform(1.55, 3.46), rng.uniform(-2.36, -0.55)
            size = rng.uniform(0.095, 0.25)
            y = -0.094
            if abs(u - CRATE_X) < 0.91 and abs(d - CRATE_D) < 0.52:
                # Only small chips are left on the cleared patch.
                d = CRATE_D + 0.57 + 0.083 * sin(i)
                size *= 0.26
                y = -size * 0.46
            visual('flora/rock_02', at(u, y, d), size, rng.random() * 6)
        for i in range(9):
            u = side * rng.uniform(1.65, 3.42)
            # Keep fronds outside the broken pew and its collapsed arm.
            # The near end faces the unobstructed part of the orbit.
            if side > 0:
                u = max(u, 2.97)
            depth = -2.11 if side > 0 else -2.68
            visual(
                'level/08/moss/papor1_',
                at(u, -0.03, rng.uniform(depth, -0.6)),
                rng.uniform(0.17, 0.42),
                rng.random() * 6,
            )
        visual('flora/roots/roots_ontop_04_', at(side * 2.77, 3.68, -3.66), 0.79, side * 1.3)
        visual('flora/bush_s_dead_006', at(side * 3.21, 0, -2.52), 0.8)
    for x, y, d, size in [
        (-3.60, 3.81, -2.41, 1.31),
        (-2.64, 3.74, -3.48, 1.14),
        (2.8, 3.77, -1.05, 0.85),
        (1.36, 3.82, -3.82, 0.52),
    ]:
        visual('flora/roots/roots_ceil_mass_03_', at(x, y, d), size, rng.random() * 6)
        visual('flora/bush_s_003', at(x, y - 0.15, d), size * 0.51, rng.random() * 6)
