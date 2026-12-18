"""Rubble masonry with solid wall cores and clipped gables."""

from math import ceil, dist, floor, hypot, sin, sqrt

from structure import at, WALL, END, PEAK, EAVE, STONE

# The 1024² rock map resolves roughly 420 texels per metre.
TILE = 2.43
PIERS = (1.32, 4.83, 8.53, 11.5)

# Centres and half-extents of prominent fieldstones, measured on the
# 1024 px Level 09 normal map. U runs right, V runs down.
FACES = (
    (76, 272, 44, 28),
    (93, 675, 43, 28),
    (103, 840, 46, 28),
    (113, 398, 51, 19),
    (117, 921, 28, 35),
    (145, 977, 30, 24),
    (161, 523, 29, 24),
    (178, 124, 50, 28),
    (197, 687, 36, 28),
    (214, 280, 38, 38),
    (246, 848, 46, 38),
    (291, 603, 67, 28),
    (312, 761, 42, 27),
    (341, 372, 49, 36),
    (357, 436, 33, 20),
    (399, 995, 45, 33),
    (409, 609, 48, 30),
    (437, 862, 30, 28),
    (443, 761, 33, 34),
    (450, 287, 42, 29),
    (557, 824, 45, 29),
    (565, 408, 31, 26),
    (567, 645, 30, 29),
    (574, 299, 47, 20),
    (604, 346, 38, 21),
    (637, 509, 34, 29),
    (663, 899, 32, 29),
    (697, 443, 53, 28),
    (713, 35, 35, 35),
    (713, 303, 32, 24),
    (730, 824, 51, 20),
    (735, 1001, 28, 23),
    (749, 102, 43, 24),
    (780, 259, 25, 23),
    (784, 971, 44, 26),
    (822, 95, 31, 26),
    (822, 875, 48, 22),
    (833, 198, 38, 28),
    (838, 767, 46, 21),
    (870, 823, 41, 24),
    (883, 260, 42, 22),
    (897, 49, 33, 36),
    (915, 982, 33, 34),
    (925, 704, 34, 29),
    (980, 114, 41, 17),
    (981, 771, 24, 29),
    (987, 205, 29, 26),
    (999, 564, 28, 29),
)


def clip(polygon, a, b, limit):
    """Keep the half-plane ax + by <= limit, preserving the face winding."""
    result = []
    x, y = polygon[-1]
    d = a * x + b * y - limit
    for u, v in polygon:
        e = a * u + b * v - limit
        if (d > 0) != (e > 0):
            t = d / (d - e)
            result.append((x + t * (u - x), y + t * (v - y)))
        if e <= 0:
            result.append((u, v))
        x, y, d = u, v, e
    return result


def rubble(profile, rng):
    """Cut unequal fieldstones to a convex outline in wall coordinates."""
    # A stretched Voronoi partition lets the longer stones bed horizontally.
    # Leave out occasional centres to vary the sizes within a course.
    width, height = 0.265, 0.182
    xs, ys = zip(*profile)
    sites = {
        (i, j): (i + rng.uniform(-0.41, 0.41), j + rng.uniform(-0.40, 0.40))
        for j in range(floor(min(ys) / height), ceil(max(ys) / height) + 1)
        for i in range(floor(min(xs) / width), ceil(max(xs) / width) + 1)
        if rng.random() > 0.115
    }
    for (i, j), (x, y) in sites.items():
        cell = profile
        for r in range(j - 3, j + 4):
            for c in range(i - 3, i + 4):
                if (c, r) == (i, j) or (c, r) not in sites:
                    continue
                u, v = sites[c, r]
                cell = clip(cell, (u - x) / width, (v - y) / height, (u * u + v * v - x * x - y * y) / 2)
                if not cell:
                    break
            if not cell:
                break

        # Round long arrises and let slivers bed down into the mortar.
        rim = []
        for k, p in enumerate(cell):
            q = cell[k - 1]
            length = dist(q, p)
            if length < 0.012:
                continue
            cut = min(0.35, rng.uniform(0.016, 0.046) / length)
            for t in (0.5,) if length < 0.095 else (cut, 1 - cut):
                rim.append((q[0] + t * (p[0] - q[0]), q[1] + t * (p[1] - q[1])))
        if len(rim) >= 5:
            yield rim


def limit_depth(rim, x, y, depth, inset):
    # At corners and roof cuts a narrow stone can be deeper than it is
    # wide. Bed those chips further into the mortar so their flanks
    # still have enough room for the wall texture.
    run = min(
        abs((x - a) * (d - b) - (y - b) * (c - a)) / hypot(d - b, c - a)
        for (a, b), (c, d) in zip(rim, rim[1:] + rim[:1])
    )
    # Keep chipped edges shallow enough to avoid sharp shadow wedges.
    return min(depth, max(0, 0.31 * run * inset - 0.002))


def triangulate_cap(cap):
    # A fan from a clipped corner can produce sub-texel slivers on a
    # broad cap. Start where the narrowest triangle has the most area.
    def smallest_triangle(i):
        x, y, _ = cap[i]
        others = cap[i + 1 :] + cap[:i]
        return min(
            abs((a - x) * (d - y) - (b - y) * (c - x)) for (a, b, _), (c, d, _) in zip(others, others[1:])
        )

    pivot = max(range(len(cap)), key=smallest_triangle)
    return cap[pivot:] + cap[:pivot]


def level(x):
    return 0.0


def settlement(x):
    # A few centimetres of sag interrupt the identical courses repeated
    # along the walls. Keep the stones on their own mortar beds.
    return 0.036 * sin(1.09 * x) + 0.012 * sin(1.93 * x)


def relief(model, point, material, rim, cx, cy, depth, scale, drift, course, *, radii=None):
    """Raise a worn plateau or a single chipped crown above a buried rim."""
    u, v = drift

    def face(points):
        uv = [((x + u * z) / TILE, (v * z - y + course(x)) / TILE) for x, y, z in points]
        corners = [point(*p) for p in points]
        if radii is None:
            model.tiled_face(material, corners, uv)
            return
        # The stock normal already supplies the sharp corners of these stones.
        # Blend the broad arc into that map instead of doubling its slope.
        a, b = radii
        origin = point(0, 0, 0)
        normals = []
        for x, y, _ in points:
            tip = point((x - cx) * depth * 0.53 / a**2, (y - cy) * depth * 0.53 / b**2, 1)
            normals.append(tuple(v - w for v, w in zip(tip, origin)))
        du, dv = map(round, uv[0])
        model.face(material, corners, uv=[(x - du, y - dv) for x, y in uv], normals=normals)

    if scale:
        cap = [(cx + (x - cx) * scale, cy + (y - cy) * scale, depth) for x, y, _ in rim]
        face(triangulate_cap(cap) if radii is None else cap)
        for i, p in enumerate(rim):
            face((rim[i - 1], p, cap[i], cap[i - 1]))
    else:
        crown = (cx, cy, depth)
        for i, p in enumerate(rim):
            face((crown, rim[i - 1], p))


def dressed(model, point, profile, piers, course):
    """Register the larger raised stones with the stock map's mortar joints."""
    length = max(x for x, _ in profile)
    top = max(y for _, y in profile)
    pitch = (top - profile[0][1]) / WALL
    texel = TILE / 1024
    # Cut shoulders follow the bed, with one longer weathered arris.
    corners = (
        (-1, 0.0),
        (-0.67, 0.82),
        (0.18, 0.95),
        (0.94, 0.56),
        (0.83, -0.47),
        (0.19, -0.9),
        (-0.72, -0.78),
    )
    for i in range(ceil(length / TILE)):
        for j in range(ceil(top / TILE)):
            for x, y, w, h in FACES:
                cx, cy = i * TILE + x * texel, (j + 1) * TILE - y * texel
                cy += course(cx)
                wear = sin(9 * cx - 7 * cy)
                slip = sin(8 * cy + 14 * cx)
                size = texel * (1.09 + 0.12 * slip)
                a, b = w * size, h * size
                if cx - a <= 0 or cx + a >= length or cy <= b or cy + b > top - (abs(cx - WALL) + a) * pitch:
                    continue
                if cy + b < EAVE and any(abs(cx - p) + a < 0.125 for p in piers):
                    continue
                # Long stones settle with a broader crown. Let the top
                # edge chip away on alternating sides of the crown.
                scale = 0.32 + 0.08 * slip if w > 33 else 0
                depth = min(0.028, min(a, b) * (0.255 + 0.031 * wear) * (1 - scale))
                rim = [
                    (cx + a * u * (1 + 0.09 * v * wear), cy + b * (v + 0.095 * u * slip), -0.001)
                    for u, v in corners
                ]
                px = cx + 0.055 * a * slip
                relief(model, point, STONE, rim, px, cy, depth, scale, (0, 0), course, radii=(a, b))


def facing(model, point, profile, rng, piers=(), course=level):
    """Worn stone relief over an existing wall, with the mortar at depth zero."""
    dressed(model, point, profile, piers, course)
    top = max(y for _, y in profile)
    for rim in rubble(profile, rng):
        cx = sum(x for x, _ in rim) / len(rim)
        cy = sum(y for _, y in rim) / len(rim)
        if cy < -0.06:
            continue

        # Alternate patches of exposed aggregate and lime worn smooth.
        wear = sin(3.2 * cx + 1.8 * cy) * sin(4.3 * cy - 1.2 * cx)
        depth = rng.uniform(0.010, 0.029) + 0.006 * wear
        if depth < 0.006:
            continue
        edge = [(x, y, rng.uniform(-0.0025, -0.0007)) for x, y in rim]

        # Damp patches settle at leaks under the eaves and wick up from the silt.
        moss = top - cy < 0.11 + 0.21 * sin(1.7 * cx) + 0.13 * wear
        damp = 0.070 + 0.17 * sin(1.7 * cx - 0.3) + 0.09 * sin(5.1 * cx) + 0.12 * wear
        moss = moss or (cy < damp and wear > 0.06)
        # Wash away the soft lime between the harder dressed stones.
        # The high-water mark follows the damp patches along the floor.
        wash = max(0, min(1, (0.18 + damp - cy) * 3.2))
        material = 'flora/moss_tile' if moss else STONE

        drift = rng.uniform(-0.18, 0.18), rng.uniform(-0.18, 0.18)
        # Large stones have worn plateaux. The rest taper to an off-centre crown.
        area = sum(x * rim[i - 1][1] - y * rim[i - 1][0] for i, (x, y) in enumerate(rim)) / 2
        if area > 0.058 and depth > 0.013:
            scale = rng.uniform(0.36, 0.56)
        else:
            scale = 0
            x, y = rng.choice(rim)
            cx += (x - cx) * 0.18
            cy += (y - cy) * 0.18
        if moss or wear > -0.18:
            depth = limit_depth(rim, cx, cy, depth * (0.76 if moss else 0.46), 1 - scale)
            depth *= 1 - wash * (0.32 if moss else 0.8)
            # Bed the returns in flatter mortar where the pier meets the wall.
            if piers and cy < EAVE:
                shoulder = min(abs(cx - p) for p in piers)
                depth *= max(0, min(1, (shoulder - 0.085) / 0.14))
            if depth > 0.002:
                relief(model, point, material, edge, cx, cy, depth, scale, drift, course)


def pier_block(model, x, d, bottom, top, width, offset, *, depth=None):
    """Align the coursed blocks with the wall, dressing the corners and bed joints."""
    # The joint is continuous even where the two beds are different sizes.
    # Run the stone texture around the corners without a reset at each chamfer.
    cut = 0.021 + 0.006 * sin(11 * bottom + 7 * d)

    # The exposed corners chip more quickly. Water and boots have
    # taken larger pieces out of the side facing the aisle at the foot.
    exposure = 0.015 + 0.021 * max(0, 1 - (bottom + 0.06) / 0.74)
    near = exposure * (0.5 + 0.5 * sin(8 * d + 6 * bottom + x))
    far = exposure * (0.5 + 0.5 * sin(12 * d - 17 * bottom))

    def row(y, inset):
        a = width * 0.5 - inset
        b = (depth * 0.5 if depth is not None else width * 0.46) - inset
        # Mitre the 45 degree corners so all eight bevels have equal slope.
        chip = cut - (2 - sqrt(2)) * inset
        front, back = chip + near, chip + far
        nw, ne, se, sw = (front, chip, chip, back) if x > 0 else (chip, front, back, chip)
        ring = (
            (-a, -b + nw),
            (-a + nw, -b),
            (a - ne, -b),
            (a, -b + ne),
            (a, b - se),
            (a - se, b),
            (-a + sw, b),
            (-a, b - sw),
        )
        return [at(x + u, y, d + v) for u, v in ring]

    last = row(bottom, 0.006)
    model.face(STONE, last, tile=TILE, offset=offset)
    shoulder = row(bottom + 0.006, 0)
    lo = offset[1]
    for ring in (shoulder, row(top - 0.009, 0), row(top, 0.008)):
        u = offset[0]
        hi = lo - dist(last[0], ring[0]) / TILE
        for i, p in enumerate(ring):
            a, b = last[i - 1], last[i]
            w = u + dist(shoulder[i - 1], shoulder[i]) / TILE
            model.tiled_face(STONE, [a, ring[i - 1], p, b], [(u, lo), (u, hi), (w, hi), (w, lo)])
            u = w
        last, lo = ring, hi
    model.face(STONE, last[::-1], tile=TILE, offset=offset)


def masonry(model, rng):
    def wall(point, length, top, ridge=None, piers=()):
        profile = [(0, top)]
        if ridge is not None:
            profile.append((WALL, ridge))
        profile.extend([(length, top), (length, -0.22), (0, -0.22)])

        # The continuous inner skin meets its neighbours at the corners.
        # The exterior skin and reveals keep sunlight out of the joints.
        inner = [point(x, y, 0) for x, y in profile]
        outer = [point(x, y, -0.24) for x, y in profile]
        # An even number of strips puts a joint exactly at the gable peak.
        # The shallow sag is well under one texel from the curved course.
        slope = (ridge - top) / WALL if ridge is not None else 0
        steps = 2 * ceil(length / 0.66)

        def crest(x):
            return x, top + slope * min(x, length - x)

        for i in range(steps):
            a, b = length * i / steps, length * (i + 1) / steps
            bed = (crest(a), crest(b), (b, -0.22), (a, -0.22))
            uv = [(x / TILE, (settlement(x) - y) / TILE) for x, y in bed]
            model.tiled_face(STONE, [point(x, y, 0) for x, y in bed], uv)
        model.face(STONE, outer[::-1], tile=TILE)
        for i in range(len(profile)):
            model.face(STONE, [outer[i - 1], outer[i], inner[i], inner[i - 1]], tile=TILE)
        facing(model, point, profile, rng, piers, settlement)

    # Bed the walls into the boards over the rafters. The roof undersides
    # are 123 mm above the pitch and 41.5 mm above the gallery wall plate.
    aisle = EAVE + 0.065
    eaves, peak = EAVE + 0.135, PEAK + 0.135
    wall(lambda s, y, z: at(-5.3 + z, y, s - 4), END + 4, aisle, piers=tuple(d + 4 for d in PIERS))
    wall(lambda s, y, z: at(WALL - z, y, END - s), END + 4, eaves, piers=tuple(END - d for d in PIERS))
    wall(lambda s, y, z: at(-5.3 + s, y, END - z), 5.3 - WALL, aisle)
    wall(lambda s, y, z: at(-WALL - s, y, -4 + z), 5.3 - WALL, aisle)
    wall(lambda s, y, z: at(WALL - s, y, -4 + z), WALL * 2, eaves, peak)
    wall(lambda s, y, z: at(s - WALL, y, END - z), WALL * 2, eaves, peak)

    # Pier blocks are keyed into the wall. Their projecting feet and caps
    # echo the stone springers across the aisle.
    for d in PIERS:
        for x in (-5.21, WALL - 0.08):
            y = -0.06
            while y < EAVE:
                end = min(EAVE, y + rng.uniform(0.18, 0.34))
                if end > EAVE - 0.14:
                    end = EAVE
                width = 0.40 if y < 0.25 or end == EAVE else rng.uniform(0.30, 0.33)
                pier_block(model, x, d, y, end, width, (rng.random(), rng.randrange(5) * 0.123))
                y = end
