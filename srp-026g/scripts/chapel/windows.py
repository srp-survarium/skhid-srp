"""Recessed east portal and the stained glass at both ends of the nave."""

from math import acos, cos, dist, hypot, pi, sin, sqrt, tau
from random import Random

from structure import BOARDS, END, STONE, at

CAME = 'level/chapel/came'
COBALT, AMBER, RUBY, OPAL, JADE, VIOLET = (
    'level/chapel/' + name for name in ('cobalt', 'amber', 'ruby', 'opal', 'jade', 'violet')
)


def polar(center, r, angle):
    return center[0] + r * cos(angle), center[1] + r * sin(angle)


def facing(points):
    """Keep mirrored and radial outlines facing into the nave."""
    (x, y), (a, b), (u, v) = points[0], points[1], points[-1]
    return points if (a - x) * (v - y) < (b - y) * (u - x) else points[::-1]


def inset(points, scale):
    x, y = (sum(axis) / len(points) for axis in zip(*points))
    return [(x + (a - x) * scale, y + (b - y) * scale) for a, b in points]


def painted_facet(panel, p, q, pivot, tint, depth):
    # Fired shading along the lead, narrowing where the paint has worn.
    x, y = p
    twice_area = abs((q[0] - x) * (pivot[1] - y) - (q[1] - y) * (pivot[0] - x))
    if twice_area < 0.00115:
        panel([p, q, pivot], tint, depth)
        return
    if tint.endswith('_dim'):
        # Catch a sliver of pale reflected light along a few old cuts.
        if sin(47 * x - 56 * y) < 0.47 or tint == OPAL + '_dim':
            panel([p, q, pivot], tint, depth)
            return
        paint = OPAL + '_dim'
    else:
        paint = tint + '_dim'

    def inner(pt):
        x, y = pt
        f = 0.12 + 0.07 * sin(71 * x + 47 * y)
        return x + (pivot[0] - x) * f, y + (pivot[1] - y) * f

    a, b = inner(p), inner(q)
    panel([p, q, b, a], paint, depth)
    panel([a, b, pivot], tint, depth)


def dressed_stone(model, rim, cap, plane, back_depth, depth, offset, *, west=False):
    # Unfold each stone from its front. Continue the same grain over
    # the chamfer and down the reveal, including the arch's radial cuts.
    back = plane(rim, back_depth)
    edge = plane(rim, depth - 0.009)
    front = plane(cap, depth)
    u, v = offset
    sign = 1 if west else -1
    uv = [(u + x / 1.5, v + sign * y / 1.5) for x, y in cap]
    model.tiled_face(STONE, front, uv)
    for i in range(4):
        j = i - 1
        a, b = uv[j], uv[i]
        length = dist(a, b)
        tx, ty = (b[0] - a[0]) / length, (b[1] - a[1]) / length

        def extend(k, extra):
            # The outer edge is longer. Keep its tangential offset
            # and unfold just the perpendicular part of the bevel.
            x, y = rim[k]
            dx, dy = x - cap[k][0], sign * (y - cap[k][1])
            along = (dx * tx + dy * ty) / 1.5
            across = (hypot(0.009, dx * ty - dy * tx) + extra) / 1.5
            return uv[k][0] + tx * along + ty * across, uv[k][1] + ty * along - tx * across

        p, q = extend(j, 0), extend(i, 0)
        model.tiled_face(STONE, [edge[j], edge[i], front[i], front[j]], [p, q, b, a])
        model.tiled_face(
            STONE,
            [back[j], back[i], edge[i], edge[j]],
            [extend(j, depth - back_depth - 0.009), extend(i, depth - back_depth - 0.009), q, p],
        )


def stud(model, x, y, depth, radius, height):
    """Faceted head of a forged pin, seated inside the timber."""

    def circle(r, d):
        return [at(x + r * cos(i * pi / 4), y - r * sin(i * pi / 4), END - d) for i in range(8)]

    base = circle(radius, depth - 0.003)
    head = circle(radius * 0.65, depth + height)
    model.face(CAME, head, tile=0.76, offset=(x, y % 1))
    for i in range(8):
        model.face(
            CAME,
            [base[i - 1], base[i], head[i], head[i - 1]],
            tile=0.76,
            offset=(x + radius * i, y % 1),
        )


def pull(model, x, depth):
    """Small iron drop ring hanging from a round boss on each leaf."""
    y = 1.034 if x < 0 else 1.029
    drop = 0.040 if x < 0 else 0.045
    stud(model, x, y, depth, 0.031, 0.009)
    stud(model, x, y, depth + 0.009, 0.014, 0.026)
    # Wrap one strip of iron around the hoop with the seam at the stud.
    step = tau * (0.037 + drop) / (2 * 16 * 0.75)
    across = tau * 0.006 / (6 * 0.75)
    prior = None
    for i in range(17):
        angle = tau * i / 16 - pi / 2
        hoop = []
        for j in range(6):
            # A hammered ring stretches at the foot and turns slightly
            # around its stud. Keep the two leaves subtly different.
            stock = 0.006 + 0.0007 * sin(5 * angle + 31 * x)
            rise = stock * cos(tau * j / 6)
            d = depth + 0.024 + stock * sin(tau * j / 6) + 0.005 * cos(angle)
            hoop.append(at(x + (0.037 + rise) * cos(angle), y - drop - (drop + rise) * sin(angle), END - d))
        if prior is not None:
            for j in range(6):
                model.face(
                    CAME,
                    [prior[j - 1], hoop[j - 1], hoop[j], prior[j]],
                    uv=[
                        (x + u * step, 0.29 + v * across)
                        for u, v in ((i - 1, j - 1), (i, j - 1), (i, j), (i - 1, j))
                    ],
                )
        prior = hoop


def portal(model, rng, stone):
    # The apex, the reveal and the cut ends of the boards all follow the
    # same two-centred arch. The grain comes from upright planks in the
    # original wood_planks_02 atlas with the damp ends near the threshold.
    spring, radius, shift = 1.31, 0.90, 0.30

    def top(x):
        return spring + sqrt(max(0, radius**2 - (abs(x) + shift) ** 2))

    # Cut the planks from the actual grain runs on wood_planks_02. The
    # edge of one leaf sits slightly proud of the other at the centre.
    edges = [-0.60, -0.486, -0.362, -0.246, -0.104, 0, 0.132, 0.244, 0.368, 0.493, 0.60]
    # Pixel ranges between seams in wood_planks_02. Use the narrower
    # runs for the two shorter widths, keeping the secondary join at 459 out.
    grain = [
        (70, 157),
        (157, 253),
        (253, 339),
        (339, 410),
        (742, 798),
        (548, 656),
        (656, 742),
        (857, 945),
        (0, 70),
        (798, 857),
    ]
    # Damp end grain has checked open near the sill. The position and
    # half-width of each split are fractions across the flat of the plank.
    splits = {0: (0.25, 0.33, 0.07), 2: (0.78, 0.48, 0.043), 6: (0.63, 0.22, 0.035), 8: (0.27, 0.39, 0.058)}
    for i, (a, b) in enumerate(zip(edges, edges[1:])):
        # A continuous dark rebate closes the fine gaps. Stop the
        # wood clear of the tallest relief stones on the wall behind.
        backing = [(a, 0), (a, top(a)), (b, top(b)), (b, 0)]
        model.face(CAME, [at(x, y, END - 0.044) for x, y in backing], tile=1.6)
        a += 0.006 if a == 0 else 0.004
        b -= 0.006 if b == 0 else 0.004
        # Match the vertical grain's texel density where the atlas
        # allows it. Leave a margin for the lower mip levels.
        left, right = grain[i]
        center = (left + right) / 2048
        depth = rng.uniform(0.078, 0.086) + (0.008 if a > 0 else 0)
        slope = 0.004 * sin(1.7 * i)
        # Chamfers catch a sliver of reflected light on each worn edge.
        profile = [
            (a, depth - slope - 0.011),
            (a + 0.007, depth - slope),
            (b - 0.007, depth + slope),
            (b, depth + slope - 0.011),
        ]
        # Follow the entire cut section, including the bevels, so
        # neither edge smears a narrow sliver of wood over the return.
        widths = [dist(p, q) for p, q in zip(profile, profile[1:])]
        total = sum(widths)
        scale = min(1 / 2.26, (right - left - 8) / (1024 * total))
        start = center - total * scale / 2
        for (x, dx), (u, du), width in zip(profile, profile[1:], widths):
            end = start + width * scale
            corners = [(0, 0), (0, top(x)), (1, top(u)), (1, 0)]

            def board_face(points):
                model.face(
                    BOARDS,
                    [at(x + (u - x) * t, y, END - dx - (du - dx) * t) for t, y in points],
                    uv=[(start + (end - start) * t, 0.975 - y / 2.26) for t, y in points],
                )

            if i in splits and x != a and u != b:
                t, length, gap = splits[i]
                tip = (t + 0.08 * sin(i + 1), length)
                border = [(t - gap, 0), *corners, (t + gap, 0)]
                for p, q in zip(border, border[1:]):
                    board_face([p, q, tip])
            else:
                board_face(corners)
            start = end
        # Face pins hold the boards to the two rails on the outside.
        x = (a + b) * 0.5
        for y in (0.293, 1.284):
            drift = sin(7 * i + y)
            stud(model, x + 0.005 * drift, y + 0.004 * drift, depth, 0.009 + 0.0015 * drift, 0.005)
        if i in (4, 5):
            pull(model, x, depth)
        for x, depth in (profile[0], profile[-1]):
            side = [at(x, y, END - d) for y, d in [(0, 0.044), (top(x), 0.044), (top(x), depth), (0, depth)]]
            model.face(CAME, side if x == a else side[::-1], tile=1.6)
    for side in (-1, 1):

        def arch(x, i):
            r = x + shift
            t = acos(shift / r) * i / 11
            return side * (r * cos(t) - shift), spring + r * sin(t)

        # The stepped timber stop follows the pointed arch. Its dark
        # inner edge sits over the board ends and its outer tongue is
        # bedded in the projecting ring of stone.
        section = [
            (0.570, 0.072),
            (0.570, 0.109),
            (0.580, 0.118),
            (0.586, 0.118),
            (0.586, 0.142),
            (0.617, 0.211),
        ]
        lengths = [0]
        for p, q in zip(section, section[1:]):
            lengths.append(lengths[-1] + dist(p, q))
        prior = [at(side * x, 0, END - d) for x, d in section]
        run = 0.0
        for j in range(12):
            row = [at(*arch(x, j), END - d) for x, d in section]
            end = run + dist(row[2], prior[2])
            for i in range(1, len(row)):
                p, q = lengths[i - 1], lengths[i]
                quad = [prior[i - 1], row[i - 1], row[i], prior[i]]
                uv = [(t / 2.2, 0.363 + v / 2.2) for t, v in [(run, p), (end, p), (end, q), (run, q)]]
                model.tiled_face('level/chapel/truss', quad[::side], uv[::side])
            prior, run = row, end
        for inner, outer, depth in [(0.608, 0.674, 0.235), (0.674, 0.812, 0.145)]:
            for i in range(7):
                lo, hi = spring * i / 7, spring * (i + 1) / 7
                stone([(side * inner, lo), (side * inner, hi), (side * outer, hi), (side * outer, lo)], depth)

            for i in range(11):
                stone([arch(inner, i), arch(inner, i + 1), arch(outer, i + 1), arch(outer, i)], depth)

    # The stream has scoured a shallow arch under the middle slab.
    # Run it all the way to the door, leaving the shoulders in the bank.
    def threshold(top, lip, underside):
        def section(x, bottom):
            tread = [(0.04, bottom), (0.04, top), (0.306, top - 0.009), (0.327, lip), (0.327, bottom)]
            return [at(x, h, END - d) for d, h in tread]

        # Follow the same stone grain over the worn lip and down the
        # face of the inlet, even where the arch interrupts its foot.
        tile = 1.66
        left = section(*underside[0])
        model.face(STONE, left, tile=tile)
        for (x, _), point in zip(underside, underside[1:]):
            right = section(*point)
            v = top
            for i in range(len(left)):
                quad = [left[i - 1], right[i - 1], right[i], left[i]]
                model.face(STONE, quad, tile=tile, offset=(x / tile, v))
                if i in (2, 3):
                    v += dist(left[i - 1], left[i]) / tile
            left = right
        model.face(STONE, left[::-1], tile=tile)

    threshold(0.056, 0.030, [(-0.664, -0.04), (-0.293, -0.04)])
    threshold(
        0.055,
        0.041,
        [
            (-0.289, -0.06),
            (-0.116, -0.06),
            (-0.105, 0.007),
            (-0.072, 0.022),
            (-0.012, 0.034),
            (0.056, 0.026),
            (0.105, 0.008),
            (0.115, -0.06),
            (0.258, -0.06),
        ],
    )
    threshold(0.049, 0.023, [(0.263, -0.04), (0.663, -0.04)])


def windows(model, rng):
    # Positive depth is measured towards the viewer from the masonry core.
    def plane(points, depth):
        return [at(x, y, END - depth) for x, y in points]

    def panel(points, mat, depth):
        # Keep the lead behind adjacent fragments on a common sheet.
        points = facing(points)
        # Local origins preserve the thin painted edges in binary16.
        u, v = (0, 0) if mat == CAME else points[0]
        model.tiled_face(mat, plane(points, depth), [((x - u) / 1.6, (v - y) / 1.6) for x, y in points])

    def bar(a, b, width, depth=0.142, mat=CAME):
        u = a[0] + a[1]
        model.beam(
            mat,
            at(*a, END - depth),
            at(*b, END - depth),
            width,
            offset=(u / 1.65 - round(u / 1.65), depth * 3),
        )

    def stone(points, depth):
        # Individually tilted stones with a full return to the wall and a
        # shallow chamfer. Avoid the thick bright rim of a square-edged trim.
        points = facing(points)
        depth += rng.uniform(-0.006, 0.006)
        rim = inset(points, 0.993)
        cap = inset(points, 0.90)
        dressed_stone(model, rim, cap, plane, 0, depth, (rng.random(), rng.random()))

    portal(model, rng, stone)

    def arc(center, r, width, start, end, steps, depth):
        # Bend one strip of lead around the curve. Neighbouring spans
        # share a radial cut so their ends cannot overlap or pull apart.
        half = width / 2

        def section(angle):
            return [
                at(*polar(center, r + offset, angle), END - depth + z)
                for offset, z in [(-half, half), (half, half), (half, -half), (-half, -half)]
            ]

        first = prior = section(start)
        u = (center[0] + center[1] + r * start) / 1.65
        v = depth * 3
        du = r * (end - start) / (steps * 1.65)
        dv = width / 1.65
        for i in range(1, steps + 1):
            row = section(start + (end - start) * i / steps)
            uv = [(u, v), (u, v + dv), (u + du, v + dv), (u + du, v)]
            for j in range(4):
                model.tiled_face(CAME, [prior[j - 1], prior[j], row[j], row[j - 1]], uv)
            prior = row
            u += du
        if end - start < tau:
            model.face(CAME, first[::-1], tile=1.65)
            model.face(CAME, prior, tile=1.65)

    def disk(center, r, depth, n=32):
        panel([polar(center, r, i * tau / n) for i in range(n)], CAME, depth)

    def jewel(corners, tone, depth, gap=0.88):
        # A hand-cut light in the black matrix. Break up the flat emissive
        # colour with dark edges, translucent facets and occasional slivers
        # of clear glass. Each triangle has its own tint, at the same depth.
        points = inset(corners, gap)
        shade = tone.removesuffix('_dim') + '_dim'
        if rng.random() < 0.065:
            # Leave chips missing at the rim. A few complete panes with a
            # cloudy surface survive in the longer runs of upright glass.
            if max(y for _, y in points) < 1.94:
                panel(points, shade, depth)
            return
        pivot = rng.choice(inset(points, 0.49))
        for i, q in enumerate(points):
            p = points[i - 1]
            pick = rng.random()
            tarnish = 0.19 if tone == OPAL else 0.46
            tint = OPAL if pick < 0.046 else shade if pick < tarnish else tone
            painted_facet(panel, p, q, pivot, tint, depth)

    def shards(center, inner, outer, start, end, count, palette, depth):
        angles = [
            start + (end - start) * (i + rng.uniform(-0.23, 0.23)) / count
            if 0 < i < count
            else start + (end - start) * i / count
            for i in range(count + 1)
        ]
        for a, b in zip(angles, angles[1:]):
            p = [
                polar(center, inner, a),
                polar(center, inner, b),
                polar(center, outer, b),
                polar(center, outer, a),
            ]
            jewel(p, rng.choice(palette), depth, 0.79)

    def cinquefoil(center, radius, rotation, tones, depth):
        # Curving pointed lobes, tapered to a narrow root around a dark hub.
        for i, tone in enumerate(tones):
            axis = rotation + tau * i / 5
            points = [
                polar(center, radius * r, axis + t)
                for r, t in [(0.08, 0), (0.56, 0.52), (0.89, 0.29), (1, 0), (0.89, -0.29), (0.56, -0.52)]
            ]
            jewel(points, tone, depth, 0.93)

    # Slim lancets. Each vertical lead strip bows slightly, continuing from
    # one course to the next. The dark shoulder and pointed heads sit above
    # alternating pale and richly coloured lengths of surviving glass.
    for x, colors in [(-1.30, (AMBER, JADE, RUBY, AMBER)), (1.30, (RUBY, AMBER, COBALT, VIOLET + '_dim'))]:
        panel([(x - 0.237, 0.754), (x - 0.237, 1.967), (x + 0.237, 1.967), (x + 0.237, 0.754)], CAME, 0.067)
        levels = [
            0.786,
            0.86,
            0.977,
            1.03,
            1.138,
            1.245,
            1.337,
            1.449,
            1.558,
            1.69,
            1.758,
            1.85,
            1.929,
            1.972,
        ]
        for col, base in enumerate(colors):
            left = x - 0.201 + col * 0.102
            right = left + 0.088
            previous = [(left, levels[0]), (right, levels[0])]
            for i, y in enumerate(levels[1:]):
                drift = 0.005 * sin(y * 13 + col)
                current = [
                    (left + drift, y + rng.uniform(-0.017, 0.017)),
                    (right + drift, y + rng.uniform(-0.017, 0.017)),
                ]
                p, q = previous
                u, v = current
                tone = base
                if i < 6:
                    # Pale, predominantly violet fragments at the foot of
                    # the sunlit lancet, brighter red on the shadowed side.
                    palette = (
                        (VIOLET, OPAL, base, RUBY, VIOLET, VIOLET)
                        if x < 0
                        else (COBALT, AMBER, base, RUBY, JADE, VIOLET)
                    )
                    tone = rng.choice(palette)
                elif i >= 11:
                    tone = rng.choice((JADE, JADE, base)) if x < 0 else rng.choice((OPAL, OPAL, AMBER))

                # Cloudy old repairs and a few clear chips running up
                # the left edge of the darker, right-hand lancet.
                if x < 0 and (i, col) in ((6, 1), (8, 0), (9, 3), (10, 1)):
                    tone = OPAL
                if x > 0 and col == 3 and i in (6, 8, 10, 11):
                    tone = (AMBER if i == 6 else OPAL) + '_dim'
                if x > 0 and col == 0 and i >= 9:
                    tone = OPAL
                if rng.random() < 0.39:
                    jewel([p, u, v], tone, 0.088)
                    flash = OPAL if x < 0 and i < 6 else COBALT
                    jewel([p, v, q], rng.choice((base, tone, flash)), 0.088)
                else:
                    jewel([p, u, v, q], tone, 0.088, 0.93)
                previous = current

        for i in range(5):
            pos = x - 0.208 + i * 0.102
            bar((pos, 0.76), (pos, 1.988), 0.013, 0.108)
        for h in (0.766, 1.022, 1.325):
            bar((x - 0.217, h), (x + 0.217, h), 0.022, 0.114)
        bar((x - 0.256, 0.746), (x + 0.256, 0.746), 0.048, 0.123, STONE)

        y = 1.974
        # Arched head with paired cusped openings and a small wheel.
        crown = (x, y + 0.105)
        disk(crown, 0.13, 0.094)
        tones = (
            (RUBY, OPAL, VIOLET, RUBY, OPAL) if x < 0 else (OPAL, OPAL + '_dim', OPAL, OPAL + '_dim', OPAL)
        )
        cinquefoil(crown, 0.109, pi / 2, tones, 0.112)
        arc(crown, 0.127, 0.013, 0, tau, 22, 0.131)
        for side in (-1, 1):
            bar((x + side * 0.238, 0.755), (x + side * 0.238, y), 0.05, 0.117, STONE)
            arc((x + side * 0.101, y - 0.075), 0.096, 0.017, 0, pi, 12, 0.122)
            for i in range(9):

                def cusp(r, j):
                    t = j * pi / 18
                    return x + side * (r * cos(t)), y + 1.252 * r * sin(t)

                stone([cusp(0.212, i), cusp(0.212, i + 1), cusp(0.268, i + 1), cusp(0.268, i)], 0.129)
                panel([(x, y), cusp(0.226, i), cusp(0.226, i + 1)], CAME, 0.069)
                if x < 0:
                    tint = rng.choice((RUBY, VIOLET, JADE))
                else:
                    tint = OPAL if i % 3 == 0 else OPAL + '_dim'
                jewel(
                    [cusp(0.159, i), cusp(0.159, i + 1), cusp(0.209, i + 1), cusp(0.209, i)],
                    tint,
                    0.089,
                    0.69,
                )

    # The wheel is deeper than the face of the stone. Its border is broken
    # into surviving runs of glass separated by missing sections of the rim.
    center = (0, 3.55)
    disk(center, 0.651, 0.063, 64)
    for i in range(32):
        a, b = tau * i / 32, tau * (i + 1) / 32
        stone(
            [
                polar(center, 0.601, a),
                polar(center, 0.601, b),
                polar(center, 0.666, b),
                polar(center, 0.666, a),
            ],
            0.125,
        )
    # The outer moulding casts a narrow shadow against the cut glass.
    arc(center, 0.604, 0.034, 0, tau, 64, 0.151)
    arc(center, 0.560, 0.011, 0, tau, 64, 0.131)
    # Large surviving lights above the wheel, then short lengths of
    # cobalt and ruby along its foot. Keep most of the rim in shadow.
    for sign in (-1, 1):
        panel(
            [(sign * x, center[1] + y) for x, y in [(0.227, 0.517), (0.388, 0.400), (0.274, 0.323)]],
            OPAL,
            0.102,
        )
    for start, end, count, tones in [
        (0.13, 0.48, 4, (AMBER, OPAL)),
        (0.99, 1.16, 3, (OPAL + '_dim', AMBER)),
        (2.54, 2.96, 7, (COBALT, COBALT, AMBER)),
        (2.99, 3.24, 4, (AMBER, AMBER, COBALT)),
        (4.02, 4.58, 5, (RUBY, COBALT)),
        (4.74, 5.26, 5, (COBALT, COBALT, RUBY)),
        (6.14, 6.28, 3, (COBALT,)),
    ]:
        shards(center, 0.410, 0.566, start, end, count, tones, 0.08)

    # Three lobes around a central cinquefoil. Their common pinwheel of
    # dividing ribs passes through all three, so the rose reads as one light.
    for i in range(3):
        axis = pi / 2 + tau * i / 3 - 0.08
        pos = polar(center, 0.319, axis)
        disk(pos, 0.257, 0.094)
        arc(pos, 0.244, 0.022, axis - 1.96, axis + 2.10, 33, 0.134)
        arc(pos, 0.220, 0.012, axis - 1.27, axis + 2.39, 22, 0.132)
        # One scroll curls into each spandrel.
        tip = polar(center, 0.461, axis + pi / 3)
        # Seat the scroll in dark lead. Otherwise the shards behind it
        # show through the tracery and cut across the pale petals.
        disk(tip, 0.094, 0.097, 20)
        arc(tip, 0.094, 0.017, axis - 1.2, axis + 3.46, 18, 0.131)
        cinquefoil(
            tip,
            0.094 if i == 2 else 0.082,
            axis,
            (OPAL,) * 5 if i == 2 else (COBALT, COBALT, AMBER, COBALT, RUBY),
            0.104,
        )
        if i == 0:
            cinquefoil(pos, 0.206, 0.60, (OPAL, OPAL, AMBER, OPAL, OPAL), 0.112)
            shards(pos, 0.17, 0.204, 1.1, 4.48, 14, (OPAL, AMBER), 0.099)
        else:
            # Remnants of vertical figural panels under small pointed canopies.
            colors = (COBALT, RUBY, JADE, JADE, RUBY) if i == 1 else (RUBY, AMBER, COBALT, JADE, RUBY)
            # Bend the lead around each figure. Use a common boundary for
            # neighbouring shards so only the thickness of the lead is lost.
            rows = []
            for k, h in enumerate((-0.18, -0.128, -0.035, 0.035, 0.073, 0.119, 0.167)):
                half = sqrt(0.195**2 - h**2)
                bend = 0.22 * sin(1.34 * k + i)
                row = []
                for j in range(6):
                    t = 0.4 * j - 1
                    u = t + (1 - t**2) * (bend + rng.uniform(-0.06, 0.06))
                    row.append((pos[0] + u * half, pos[1] + h))
                rows.append(row)
            for k, (bottom, top_row) in enumerate(zip(rows, rows[1:])):
                for j, color in enumerate(colors):
                    tint = color
                    # Only a band of jade survives amid violet repairs.
                    if i == 2 and j == 3 and k in (0, 2):
                        tint = VIOLET
                    if k >= 3:
                        tint = rng.choice((RUBY, RUBY, AMBER) if i == 2 else (COBALT, JADE))
                    jewel([bottom[j], top_row[j], top_row[j + 1], bottom[j + 1]], tint, 0.108, 0.91)
            arc(pos, 0.191, 0.017, axis - 1.74, axis + 0.83, 16, 0.126)

        # Tapered lancets in the spaces between the roundels.
        gap = axis + pi / 3
        for sign in (-1, 1):
            jewel(
                [
                    polar(center, 0.175, gap),
                    polar(center, 0.318, gap + sign * 0.153),
                    polar(center, 0.374, gap + sign * 0.065),
                    polar(center, 0.337, gap),
                ],
                AMBER + '_dim' if i == 1 else OPAL + '_dim',
                0.119,
                0.84,
            )

    disk(center, 0.152, 0.147)
    center_tones = (COBALT, VIOLET, COBALT, COBALT, VIOLET)
    cinquefoil(center, 0.104, pi / 2, [t + '_dim' for t in center_tones], 0.16)
    arc(center, 0.148, 0.015, 0, tau, 26, 0.168)


WEST_GLASS_D = -3.902


def west_lancet(model, rng, side):
    """Two remnants of one design. The glass behind the pew has mostly fallen out."""
    indigo, smoke, garnet, ochre, honey = (
        'level/chapel/' + name for name in ('indigo', 'smoke', 'garnet', 'ochre', 'honey')
    )
    x = side * 1.985
    broken = side > 0
    spring = 2.73
    cuts = Random(865 + side)
    dressing = Random(1580 + side)

    def plane(points, d):
        return [at(x + u, y, d) for u, y in points]

    def panel(points, tone, d):
        # The west elevation faces the opposite direction to the rose.
        corners = facing(points)[::-1]
        a, b = (0, 0) if tone == CAME else corners[0]
        model.tiled_face(tone, plane(corners, d), [(u - a, y - b) for u, y in corners])

    def lead(a, b, width=0.012, d=-3.878):
        # Sample a different part of the stock iron along each
        # hand-bent length of lead, including the fine leaf veins.
        model.beam(
            CAME,
            at(x + a[0], a[1], d),
            at(x + b[0], b[1], d),
            width,
            tile=0.66,
            offset=(a[1] / 0.66 % 1, (x + a[0]) / 0.66 % 1),
        )

    def jewel(points, tone, gap=0.91, damage=0):
        points = inset(points, gap)
        pivot = cuts.choice(inset(points, 0.41))
        for i, tip in enumerate(points):
            if damage > 0 and cuts.random() < damage:
                continue
            glint = cuts.random()
            shade = tone + '_dim' if glint < 0.42 else tone
            if glint > 0.988:
                shade = honey
            painted_facet(panel, points[i - 1], tip, pivot, shade, -3.89)

    def stone(points):
        # Thin mortar joints and a worn bevel around each separate block.
        points = facing(points)[::-1]
        rim = inset(points, 0.981)
        cap = inset(points, 0.87)
        d = cuts.uniform(-3.795, -3.778)
        dressed_stone(model, rim, cap, plane, -3.985, d, (dressing.random(), dressing.random()), west=True)

    # A two-centred arch springs from narrow dressed jambs. Run a border
    # of small cut lights up the shoulders and over a six-petalled wheel.
    panel([(-0.266, 1.23), (0.266, 1.23), (0.266, spring), (-0.266, spring)], CAME, -3.913)
    for sign in (-1, 1):

        def arc(radius, i):
            angle = acos(0.10 / radius) * i / 10
            return sign * (radius * cos(angle) - 0.10), spring + 1.29 * radius * sin(angle)

        for i in range(7):
            a = 1.23 + i * (spring - 1.23) / 7
            b = 1.23 + (i + 1) * (spring - 1.23) / 7
            stone([(sign * 0.242, a), (sign * 0.34, a), (sign * 0.34, b), (sign * 0.242, b)])
        for i in range(10):
            stone([arc(0.342, i), arc(0.44, i), arc(0.44, i + 1), arc(0.342, i + 1)])
            panel([(0, spring), arc(0.368, i), arc(0.368, i + 1)], CAME, -3.913)
            lead(arc(0.335, i), arc(0.335, i + 1), 0.019)
            if not broken or i not in (2, 6):
                jewel(
                    [arc(0.288, i), arc(0.327, i), arc(0.327, i + 1), arc(0.288, i + 1)],
                    (garnet, ochre, OPAL, ochre)[i % 4],
                    0.83,
                )
        lead((sign * 0.235, 1.24), (sign * 0.235, spring), 0.019)

    center = (0, spring + 0.167)
    for i in range(30):
        lead(polar(center, 0.142, tau * i / 30), polar(center, 0.142, tau * (i + 1) / 30), 0.016)
    for i in range(6):
        angle = pi / 2 + tau * i / 6
        petal = [
            polar(center, r, angle + t)
            for r, t in [(0.027, 0), (0.077, 0.47), (0.109, 0.32), (0.133, 0), (0.109, -0.32), (0.077, -0.47)]
        ]
        if not broken or i != 3:
            jewel(petal, (honey, ochre)[i % 2], 0.96, 0.09 if broken else 0)
        if broken and i != 3:
            # The blue rim is still held by the round lead came. The
            # petal at the foot of the wheel fell with the broken bay.
            jewel(
                [
                    polar(center, r, angle + t)
                    for r, t in [(0.117, 0.37), (0.076, 0.5), (0.118, 0.68), (0.136, 0.525)]
                ],
                indigo,
            )
    jewel([polar(center, 0.023, tau * i / 8) for i in range(8)], garnet)

    # The trunk forks into three paired sprays of willow leaves. Share
    # the curved edges of the stems with the blue field and solder a
    # narrow rib down each leaf. Broken cames retain a few coloured tips.
    bottom = 1.269
    step = (spring - bottom) / 13
    for sign in (-1, 1):

        def point(u, y):
            return sign * u, y

        def strip(a, b, color, damage):
            jewel([a[0], a[1], b[1], b[0]], color, 0.94, damage)

        # A thin braided border of ruby glass is interrupted by pale
        # lozenges. Break the symmetry a little at the hand-cut joints.
        lo, hi = rng.uniform(-0.006, 0.006), rng.uniform(-0.006, 0.006)
        last = point(0.177, bottom), point(0.23, bottom)
        for i in range(13):
            y = bottom + step * (i + 1)
            row = (
                point(0.177, y + lo + rng.uniform(-0.006, 0.006)),
                point(0.23, y + hi + rng.uniform(-0.006, 0.006)),
            )
            wear = rng.random()
            if not broken or wear > 0.18:
                chip = 0.19 if broken else 0
                if i % 3 == 0:
                    a, b = last
                    c, e = row
                    inner, outer = point(0.178, y - step / 2), point(0.229, y - step / 2)
                    low, high = point(0.203, y - step), point(0.203, y)
                    jewel([inner, low, outer, high], honey, 0.89, chip)
                    for corner in [(a, low, inner), (b, outer, low), (c, inner, high), (e, high, outer)]:
                        jewel(corner, garnet, damage=chip)
                else:
                    strip(last, row, garnet if i % 3 == 1 else ochre, chip)
            last = row
        lead(point(0.173, bottom), point(0.173, spring), 0.013)

        # Each lancet is built up in courses. Keep the centre of the
        # broken window clear of the two openings facing the sun.
        sway = rng.uniform(-0.004, 0.004)
        drift = rng.uniform(-0.003, 0.003)
        for i in range(13):
            y = bottom + step * (i + 1)
            left, right = y + rng.uniform(-0.013, 0.013), y + rng.uniform(-0.013, 0.013)
            wear = rng.random()
            if i % 4 == 0:
                # Meet the next spray along a single saddle bar.
                left = right = y
            if i == 0:
                if not broken or sign < 0:
                    strip(
                        (point(0.01, bottom), point(0.166, bottom)),
                        (point(0.01, left), point(0.166, right)),
                        indigo,
                        0.38 if broken else 0,
                    )
                section = point(0.01, left), point(0.166, right)
                continue

            course = (i - 1) % 4
            if course == 0:
                # The lead between two consecutive sprays.
                a, b = section
                prior = [a, point(0.019, a[1]), point(0.027, a[1]), point(0.036, a[1]), b]
            # Each shoot leans independently. Keep the narrow tips and
            # the cut against the garnet border inside their original bay.
            arc_bias = sin(1.7 * ((i - 1) // 4) + 1.1 * sign)
            centre = (0.057, 0.097, 0.128, 0.148)[course] + sway
            centre += (0.004, 0.006, 0.003, 0.005)[course] * arc_bias
            width = (0.036, 0.055, 0.027, 0.005)[course] * (1 - 0.08 * arc_bias)
            skew = 0 if course == 3 else drift + 0.011 * arc_bias
            row = [
                point(0.009, left),
                point(centre - width, y + skew),
                point(centre, y),
                point(centre + width, y - skew),
                point(0.166, right),
            ]
            if not broken or (i < 7 and wear > 0.21):
                chip = 0.21 if broken else (0.39 if wear < 0.065 else 0)
                field = smoke if i in (3, 5, 9) else indigo
                for j, tint in enumerate((field, ochre, honey if course in (1, 2) else ochre, field)):
                    strip(prior[j : j + 2], row[j : j + 2], tint, chip)
                for j in (1, 2, 3):
                    lead(prior[j], row[j], 0.006 if j == 2 else 0.009)
            prior = row
            section = row[0], row[-1]
    if broken:
        # The remaining upright is bowed away from the top opening.
        lead((0, 1.26), (0, 2.34))
        lead((0, 2.34), (-0.012, 2.625))
        lead((-0.012, 2.625), (0, spring))
    else:
        lead((0, 1.26), (0, spring))
    for y in (1.263, 1.83, 2.738):
        lead((-0.245, y), (0.245, y), 0.019, -3.865)

    if broken:
        # Two broken lights between the boards. The tilted edges share
        # one mottled field behind the surviving coloured slips. Trace
        # the narrow courses separately so the fan never fills a notch.
        def broken_light(rows):
            for (a, y, b), (c, h, e) in zip(rows, rows[1:]):
                points = [(a, y), (b, y), (e, h), (c, h)]
                uv = [(0.53 + u, 0.43 + (2.54 - v)) for u, v in points]
                model.tiled_face('level/chapel/clouded', plane(points, WEST_GLASS_D), uv)

        broken_light(
            [
                (-0.056, 2.393, 0.039),
                (-0.102, 2.464, 0.125),
                (-0.069, 2.479, 0.112),
                (-0.138, 2.565, 0.141),
                (-0.083, 2.649, 0.099),
                (-0.047, 2.696, 0.126),
                (-0.031, 2.732, 0.064),
            ]
        )
        broken_light(
            [
                (0.046, 2.047, 0.129),
                (0.005, 2.133, 0.109),
                (0.027, 2.145, 0.128),
                (0.009, 2.222, 0.101),
                (0.049, 2.306, 0.119),
                (0.069, 2.356, 0.092),
            ]
        )
        for shard, tint in [
            ([(-0.142, 2.71), (-0.133, 2.565), (-0.044, 2.62), (-0.021, 2.676), (-0.049, 2.721)], indigo),
            ([(-0.114, 2.477), (-0.01, 2.459), (-0.008, 2.58), (-0.049, 2.564)], garnet),
            ([(0.008, 2.721), (-0.003, 2.65), (0.030, 2.674), (0.072, 2.723)], ochre),
            ([(0.144, 2.491), (0.121, 2.656), (0.076, 2.594), (0.057, 2.55)], indigo),
            ([(0.006, 2.317), (0.052, 2.317), (0.023, 2.217), (0.007, 2.197)], garnet),
            ([(0.142, 2.101), (0.136, 2.236), (0.068, 2.202), (0.038, 2.158)], ochre),
            ([(-0.167, 2.388), (-0.123, 2.432), (-0.128, 2.504), (-0.151, 2.494)], smoke),
            ([(0.031, 2.399), (0.119, 2.43), (0.096, 2.493), (0.053, 2.463)], garnet),
            ([(0.097, 2.702), (0.133, 2.648), (0.165, 2.61), (0.165, 2.725)], honey),
            ([(-0.166, 2.068), (-0.091, 2.081), (-0.068, 2.178), (-0.157, 2.119)], indigo),
            ([(-0.147, 2.184), (-0.111, 2.225), (-0.123, 2.315), (-0.167, 2.341)], honey),
            ([(-0.091, 2.203), (-0.019, 2.238), (-0.031, 2.303), (-0.111, 2.327)], smoke),
        ]:
            jewel(shard, tint, 0.98)
        # Twisted lengths of lead still grip the exposed broken edges.
        for start, elbow, tip in [
            ((-0.173, 2.601), (-0.132, 2.567), (-0.068, 2.607)),
            ((0.173, 2.564), (0.141, 2.492), (0.080, 2.533)),
            ((0.173, 2.209), (0.133, 2.233), (0.081, 2.207)),
            ((-0.173, 2.466), (-0.091, 2.51), (-0.047, 2.583)),
            ((0.173, 2.611), (0.11, 2.583), (0.025, 2.506)),
            ((-0.173, 2.158), (-0.085, 2.184), (-0.039, 2.255)),
        ]:
            lead(start, elbow, 0.011, -3.881)
            lead(elbow, tip, 0.008, -3.881)
    else:
        # Blue slips follow the wheel at the spring of the intact arch.
        # The outer edge meets the braid.
        for sign in (-1, 1):
            last = (sign * 0.016, spring + 0.020), (sign * 0.089, spring + 0.018)
            for i, (u, h) in enumerate(((0.183, 0.021), (0.18, 0.076), (0.164, 0.131))):
                a, b = polar(center, 0.15, -1.02 + i * 0.438)
                row = (sign * a, b), (sign * u, spring + h)
                jewel([last[0], row[0], row[1], last[1]], smoke if i == 1 else indigo, 0.90)
                last = row

    model.beam(STONE, at(x - 0.405, 1.214, -3.806), at(x + 0.405, 1.214, -3.806), 0.327, 0.108)
