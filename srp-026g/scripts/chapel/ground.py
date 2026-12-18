"""Nave floor, spring and vegetation."""

from math import cos, exp, hypot, pi, sin

from mesh import add, cross, mul, sub, unit
from structure import OAK, SOIL, blade_uv

# World z, x and half-width of the channel. The bends pass the island
# stone, then come back towards the foot of the double door.
BENDS = (
    (-0.68, 0.21, 0.32),
    (0.25, 0.34, 0.51),
    (0.92, 0.41, 0.49),
    (1.58, 0.52, 0.54),
    (2.14, 0.61, 0.56),
    (2.79, 0.94, 0.52),
    (3.45, 1.28, 0.47),
    (4.11, 1.44, 0.58),
    (4.86, 1.32, 0.76),
    (5.66, 1.31, 0.64),
    (6.53, 1.83, 0.34),
    (7.26, 2.51, 0.31),
    (8.39, 2.78, 0.29),
    (9.21, 3.23, 0.24),
    # Pinch the last reach through the broken centre of the sill.
    (9.74, 3.338, 0.175),
    (10.05, 3.415, 0.094),
    (10.41, 3.517, 0.094),
    (10.54, 3.554, 0.094),
)


# Eight samples trace each bank up to its dry lip. Eight more resolve
# the transition from silt to a dry surface along the outer bank.
WASH_STEPS = 8
SILT_EDGE = 7 + WASH_STEPS


def relief(x, z):
    """The central player and both squad places stand on the y=0 plane."""
    outer = min(1, max(abs(x) - 1.7, z - 1.04, -z - 0.78, 0) * 2)
    left = exp(-((x + 1.8) ** 2 + (z - 1.56) ** 2))
    right = exp(-((x - 2.66) ** 2 + (z - 1.46) ** 2))
    return outer * (0.13 * left + 0.084 * right + 0.013 * sin(4.4 * x + z) * sin(3.2 * z - x))


def smooth(t):
    t = min(1, max(0, t))
    return t * t * (3 - 2 * t)


def stream():
    # Catmull-Rom interpolation keeps the bends tangent through the control points.
    knots = (BENDS[0],) + BENDS + (BENDS[-1],)
    for i, (start, end) in enumerate(zip(BENDS, BENDS[1:])):
        # Sample the near banks more closely so the moss can break up
        # around individual stones without a stepped silhouette.
        steps = round((end[0] - start[0]) / (0.055 if start[0] < 2.8 else 0.064))
        for j in range(0 if i == 0 else 1, steps + 1):
            t = j / steps
            yield tuple(
                b + (c - b) * smooth(t) + 0.5 * t * (1 - t) * ((c - a) * (1 - t) - (d - b) * t)
                for a, b, c, d in zip(*knots[i : i + 4])
            )


def water_section(left, right, z):
    # The current leaves two short wakes behind the island and the
    # smaller stone upstream. The shader adds moving fine ripples.
    def height(x, z):
        shore = min(x - left, right - x)
        # A tighter eddy around the pegs of the kettle step.
        wake = hypot(x - 1.73, z - 3.55)
        ripple = 0.00145 * sin(31 * wake) * smooth((0.55 - wake) / 0.52)
        # More agitation as the current squeezes through the narrow sill.
        amplitude = 0.0014 + 0.0012 * smooth((z - 9.2) / 0.62)
        ripple += amplitude * sin(29 * z + 14 * x) * smooth((0.42 - shore) / 0.27)
        for u, v, crest in ((0.86, 3.09, 0.00245), (1.36, 4.12, 0.0022)):
            r = hypot(x - u, z - v)
            ripple += crest * sin(23 * r) * exp(-1.35 * r) * smooth((v - z + 0.28) / 0.46)
        # Curved crests where the divided flow rejoins behind the upstream stone.
        run = 4.12 - z
        side = hypot(x - 1.36 + 0.14 * run, 0.045)
        crest = sin(25 * (run + 0.72 * side))
        ripple += 0.00165 * crest * exp(-12 * side**2 - 7 * (run - 0.52) ** 2)
        # A slight fall from the broken threshold, dropping further
        # where the stream soaks into the gravel at the foot of the bank.
        inlet = smooth((z - 0.8) / 9.3)
        wash = smooth((1.2 - z) / 0.5)
        return -0.0075 + 0.0015 * inlet - 0.003 * wash + ripple * smooth(shore / 0.09)

    section = []
    for i in range(21):
        x = left + (right - left) * i / 20
        # Use the same slope on both sides of each edge so reflected
        # windows carry across the quads when the camera moves.
        dx = height(x - 0.001, z) - height(x + 0.001, z)
        dz = height(x, z - 0.001) - height(x, z + 0.001)
        section.append(((x, height(x, z), z), (dx, 0.002, dz)))
    return section


def banks():
    # Set the water just below grade. Its surface continues under the flat
    # foreground, surfacing gradually where the bed starts to dip.
    for z, x, r in stream():
        # Straighten the bed through the hand-cut opening. Both sides
        # of its 21 cm throat have to meet the stone jambs above water.
        meander = smooth((10.05 - z) / 0.63)
        left = x - r - meander * (0.047 * sin(6.7 * z) + 0.019 * sin(15 * z))
        right = x + r + meander * (0.046 * sin(5.4 * z) - 0.014 * sin(11 * z))
        fade = smooth((z - 0.90) / 1.38)
        # A shallow tongue reaches forward between the two squad positions.
        shallows = smooth((z - 0.53) / 1.13) * smooth((2.3 - z) / 1.1)
        row = []
        for side, bank in ((-1, left), (1, right)):
            # Give the silt its own shoreline, spreading further beneath the
            # left rubble and curving around the two banks independently.
            wash = 0.64 + 0.16 * sin(3.6 * z + side) + 0.06 * sin(9 * z - side)
            wash += (0.86 if side < 0 else 0.13) * smooth((3.1 - z) / 2.0)
            wash += 0.055 * sin(18 * z + side * 4) + 0.028 * sin(29 * z)
            wash = max(0.39, wash)
            rim = meander * (0.008 * sin(7 * z + side) + 0.004 * sin(12 * z))
            slope = [
                (x + (bank - x) * 0.27, -0.109 + rim),
                (x + (bank - x) * 0.59, -0.068 + rim),
                (x + (bank - x) * 0.71, -0.046 + rim),
                (x + (bank - x) * 0.83, -0.024 + rim),
                (x + (bank - x) * 0.915, -0.0165 + rim),
                (bank, -0.009 + rim),
                (bank + side * (0.024 + 0.086 * meander), 0.012 + rim * 0.6),
                (bank + side * 0.28, 0.022 + rim),
            ]
            # Keep short spans even where the wet stain fans out. Otherwise a
            # long face cuts across the edge of the squad's level footing.
            for i in range(1, WASH_STEPS + 1):
                f = i / WASH_STEPS
                slope.append((bank + side * (0.28 + f * (wash - 0.28)), 0.022 - 0.015 * f))
            slope.extend((bank + side * (wash + d), 0) for d in (0.29, 0.61, 0.97, 1.4, 2.1, 3.0, 4.2, 5.7))
            slope.append((side * 11, 0))
            for u, h in reversed(slope) if side < 0 else slope:
                tongue = smooth((0.35 - abs(u - 0.30)) / 0.24)
                depth = max(fade, 0.83 * shallows * tongue) if h < 0 else fade
                # Level the shoulders beneath the sill but keep the bed
                # below the water all the way to the back of the recess.
                shoulder = max(meander, smooth((abs(u - x) - 0.5) / 0.32))
                sill = min(0, h) + 0.47 * max(0, -0.009 - h)
                height = relief(u, z) * shoulder + (h * shoulder + sill * (1 - shoulder)) * depth
                row.append((u, height, z))
        water = water_section(left - 0.15, right + 0.15, z)
        yield row, water


def gravel_uv(x, y, z, tile=2.0, warp=0.05):
    # The fine earth between the larger stones in trash_dirt_moss is near
    # (0.8, 0.4). Keep that patch underfoot and turn the strata up the bank.
    return (
        0.8 + (x + 0.21 * z - warp * sin(3.7 * x + z)) / tile,
        0.4 + (0.23 * x - z + warp * sin(3.1 * z - x)) / tile,
    )


def moss_cover(x, y, z):
    # Narrow fingers of moss follow the shoreline, spreading out under
    # the gravel lip, the left pile and behind the small foreground stone.
    shade = max(
        1 - ((x - cx) / width) ** 2 - ((z - cz) / length) ** 2
        for cx, cz, width, length in [
            (-0.085, 1.60, 0.46, 0.46),
            (-0.285, 1.38, 0.26, 0.23),
            (0.17, 1.56, 0.22, 0.28),
            (0.14, 2.31, 0.28, 0.76),
            (-0.44, 2.95, 0.54, 0.53),
            (-1.49, 1.18, 0.41, 0.27),
            (-1.36, 0.68, 0.22, 0.32),
            (-1.30, 0.87, 0.29, 0.24),
            (-0.198, 0.29, 0.266, 0.459),
            (-0.388, 0.417, 0.154, 0.313),
            (0.01, 0.031, 0.27, 0.342),
            (1.24, 1.46, 0.15, 0.27),
            (1.49, 2.78, 0.14, 0.26),
        ]
    )
    growth = 0.36 * sin(18 * x + 13 * z) + 0.33 * sin(27 * z - 7 * x) + 0.19 * sin(36 * x + 26 * z)
    # Gravel pokes through the thinner moss on the high, drier side.
    flecks = 0.52 * sin(39 * x - 41 * z) + 0.4 * sin(28 * x + 31 * z)
    # Let the moss follow the submerged contours right under the sill,
    # breaking into fingers only where the stream runs out into the gravel.
    bed = min((-y - 0.029) / 0.023, (z - 2.19) / 0.33)
    return max(shade, bed) + growth + (flecks - 0.23) * smooth((2.3 - z) / 1.3)


def floor(frame):
    def patch(material, quad):
        # Keep the direction and scale of the gravel continuous through the
        # transition to damp soil. Break up repeated markings on long runs.
        frame.tiled_face(
            material,
            quad,
            uv=[gravel_uv(*p) for p in quad],
        )

    def area(a, b, c):
        return abs((a[0] - c[0]) * (b[2] - c[2]) - (a[2] - c[2]) * (b[0] - c[0]))

    def clipped(material, polygon):
        # A cut parallel to a short edge can leave a sliver whose
        # UVs collapse at half precision. Choose the diagonal with
        # the larger minimum triangle area in the plane of the bank.
        if len(polygon) == 4:
            a, b, c, d = polygon
            if min(area(a, b, c), area(a, c, d)) < min(area(b, c, d), area(b, d, a)):
                polygon = [b, c, d, a]
        if polygon:
            patch(material, polygon)

    def bank_patch(quad):
        # Split the triangles along the moss outline. Both materials meet
        # at the same vertices, with no overlapping decals or square corners.
        values = [moss_cover(*p) for p in quad]
        if max(values) <= 0:
            patch('level/chapel/silt', quad)
            return
        if min(values) > 0:
            patch('flora/moss_tile', quad)
            return
        for triangle in ((0, 1, 2), (0, 2, 3)):
            moss, dirt = [], []
            for n, b in enumerate(triangle):
                a = triangle[n - 1]
                if (values[a] > 0) != (values[b] > 0):
                    # Avoid slivers that collapse when UVs round to half precision.
                    t = max(0.08, min(0.92, values[a] / (values[a] - values[b])))
                    point = tuple(u + (v - u) * t for u, v in zip(quad[a], quad[b]))
                    moss.append(point)
                    dirt.append(point)
                (moss if values[b] > 0 else dirt).append(quad[b])
            clipped('flora/moss_tile', moss)
            clipped('level/chapel/silt', dirt)

    def dry_end(section, depths):
        for z in depths:
            other = [(x, relief(x, z), z) for x, _, _ in section]
            a, b = (section, other) if z < section[0][2] else (other, section)
            for k in range(len(section) - 1):
                patch(SOIL, [a[k], a[k + 1], b[k + 1], b[k]])
            section = other

    sections = banks()
    prior, last_water = next(sections)
    dry_end(prior, (-0.84, -1.32, -2, -3, -4, -5, -7, -10))
    bed = len(prior) // 2 - 1
    for row, water in sections:
        z = row[0][2]
        for k in range(len(row) - 1):
            offset = abs(k - bed)
            quad = [row[k], row[k + 1], prior[k + 1], prior[k]]
            if offset <= SILT_EDGE and z > -0.3:
                bank_patch(quad)
                continue
            elif offset <= SILT_EDGE:
                material = 'level/chapel/silt'
            else:
                material = SOIL
            patch(material, quad)
        for i in range(1, len(water)):
            sheet, normals = zip(water[i - 1], water[i], last_water[i], last_water[i - 1])
            uv = [(x + 0.23 * z, 0.23 * x - z) for x, _, z in sheet]
            frame.face('level/chapel/brook', sheet, uv=uv, normals=normals)
        prior, last_water = row, water
    dry_end(prior, (10.77, 11, 12, 16))


def fern(frame, x, z, size):
    base = (x, relief(x, z), z)
    # The two original leaves share a stem in the last tenth of the
    # lvl8_bigtree atlas. Wrap each around a raised midrib, arching from the
    # same crown. The drooping outer fronds shield the bare stalks.
    for dx, dy, dz, arch, width, tip, bend in [
        (-0.298, 0.658, 0.18, 0.089, 0.162, 0.5, 0.038),
        (0.057, 0.436, 0.16, 0.09, 0.076, 1.0, 0.004),
        (0.424, 0.536, 0.018, 0.062, 0.167, 0.5, 0.029),
        (-0.338, 0.352, -0.035, 0.066, 0.085, 1.0, -0.018),
        (0.118, 0.477, -0.061, 0.043, 0.069, 0.5, 0.006),
        (0.403, 0.040, -0.143, 0.102, 0.106, 1.0, 0.033),
        (-0.118, 0.17, -0.285, 0.062, 0.109, 0.5, 0.005),
        (0.208, 0.183, -0.237, 0.042, 0.086, 1.0, 0.015),
    ]:
        rows = []
        for i in range(7):
            t = i / 6
            # Roll toward the drooping tip without turning the short
            # fronds back on themselves at the crown.
            roll = (1 - 2 * t) * 2.4
            rx, ry = dx + bend * roll, dy + arch * roll
            side_x, side_y = ry / hypot(rx, ry), -rx / hypot(rx, ry)
            # Leave the bare end of each atlas stem inside the crown.
            blade = 0.06 + 0.94 * t
            center = 0.956 - (0.014 if tip == 0.5 else 0.002) * blade
            v = 0.75 + (tip - 0.75) * blade
            stalk = -0.041 + dy * t + 0.024 * smooth(4 * t)
            row = []
            for side in (-1, 0, 1):
                point = (
                    dx * t + 4 * bend * t * (1 - t) + side_x * width * side,
                    stalk + 4 * arch * t * (1 - t) + side_y * width * side,
                    dz * t + 0.021 * abs(side) + 0.016 * side * (1 - 2 * t),
                )
                row.append((add(base, mul(point, size)), blade_uv(center, side, v)))
            rows.append(row)
        for i, (a, b) in enumerate(zip(rows, rows[1:])):
            # A raised midrib follows the fold and tapers before the tip.
            if i < 5:
                frame.beam(OAK, a[1][0], b[1][0], size * (0.005 - 0.00045 * i))
            for k in (0, 1):
                points, tex = zip(a[k], b[k], b[k + 1], a[k + 1])
                # Each blade turns as it unfolds. Shade the two planes
                # of the fold separately, preserving the atlas coordinates.
                for corner in (1, 2):
                    frame.face(
                        'level/chapel/frond',
                        (points[0], points[corner], points[corner + 1]),
                        uv=(tex[0], tex[corner], tex[corner + 1]),
                    )


def pebble(frame, x, y, z, size, angle):
    # A small, worn, light-coloured stone with the same sandy surface on
    # its upper face and flanks. Bury its widest ring in the soil.
    material = 'level/chapel/earth'

    # A low crown leans away from the viewer, exposing a shallower
    # slope towards the foot of the stone instead of a vertical rim.
    def axis(rise):
        h = size * rise
        return x + 0.045 * h, y + 0.94 * h, z + 0.24 * h

    rings = []
    segments = 27
    arc = 0.0
    center = (-0.1309, 0.2539)
    profile = (
        (0.15, 1.067),
        (0.364, 0.96),
        (0.599, 0.797),
        (0.783, 0.563),
        (0.935, 0.245),
        (1.04, -0.22),
    )
    previous = (0, profile[0][1])
    for radius, rise in profile:
        # The flanks have more surface than a planar projection suggests.
        # Expand the outer UV rings to keep the grains round at the foot.
        arc += hypot(radius - previous[0], rise - previous[1])
        previous = radius, rise
        grain = size * arc * (1 + 0.125 * arc**2) / 2.05
        cx, cy, cz = axis(rise)
        ring = []
        coords = []
        for i in range(segments):
            a = angle + i * 2 * pi / segments
            r = size * radius * (1 + 0.047 * sin(3 * a) + 0.022 * cos(4 * a) + 0.011 * sin(7 * a))
            coords.append((center[0] + grain * cos(a), center[1] - grain * 0.882 * sin(a)))
            ring.append(
                (
                    cx + cos(a) * r,
                    cy - 0.034 * size * radius * cos(a),
                    cz + (0.882 * sin(a) - 0.234 * cos(a)) * r,
                )
            )
        rings.append((ring, coords))

    # Smooth the worn flanks across successive rings. Average the two
    # radial slopes before crossing with the tangent around the stone.
    cap = axis(profile[0][1])
    prior = [(cap, center, (0, 1, 0))] * segments
    for k, (ring, coords) in enumerate(rings):
        current = []
        for i, point in enumerate(ring):
            tangent = sub(ring[(i + 1) % len(ring)], ring[i - 1])
            slope = unit(sub(point, prior[i][0]))
            if k + 1 < len(rings):
                slope = add(slope, unit(sub(rings[k + 1][0][i], point)))
            current.append((point, coords[i], cross(tangent, slope)))
        for i in range(len(ring)):
            face = [current[i - 1], prior[i - 1]]
            if k:
                face.append(prior[i])
            face.append(current[i])
            points, uv, normals = zip(*face)
            frame.face(material, points, uv=uv, normals=normals)
        prior = current


def ground(frame, visual, rng):
    floor(frame)
    # A few chips lodged in the shallows, from the dry tip back into
    # the current. Only their crowns break the surface.
    for x, y, z, size, yaw in [
        (0.382, -0.013, 0.765, 0.024, 0.35),
        (0.407, -0.013, 0.856, 0.034, 2.4),
        (0.356, -0.020, 0.925, 0.029, 0.25),
        (0.527, -0.012, 0.902, 0.036, 1.3),
        (0.562, -0.009, 0.963, 0.022, 5.1),
    ]:
        visual('flora/rock_06', (x, y, z), (size, size * 0.55, size), yaw)
    pebble(frame, -0.164, 0, 0.604, 0.11, 0.13)
    # The left foreground is a fan of fallen masonry beneath the gallery,
    # with a low flat stone at the base of the idol.
    for index, x, y, z, size, yaw, roll in [
        (2, -3.64, -0.05, 2.14, 0.24, 1.2, 0.23),
        (3, -3.65, 0.26, 1.39, (0.33, 0.56, 0.33), 1.9, 0.18),
        (8, -3.84, 0.02, 1.02, (0.18, 0.19, 0.17), 2.1, 0.21),
        (8, -3.18, -0.052, 1.92, (0.183, 0.233, 0.15), -0.37, 0.22),
        (5, -2.91, 0.05, 1.64, (0.35, 0.25, 0.31), 1.62, -0.29),
        (2, -2.61, 0.055, 1.76, (0.123, 0.24, 0.165), 0.24, -0.19),
        (5, -2.62, 0.05, 1.61, (0.405, 0.30, 0.255), 2.0, 0.35),
        (1, -2.08, 0.015, 1.59, (0.15, 0.205, 0.164), 0.77, 0.03),
        (3, -2.09, 0.045, 1.11, 0.128, -0.22, 0.11),
        (3, -3.78, 0.04, 1.83, 0.39, 1.98, 0.12),
        (5, -1.92, 0.023, 0.99, (0.142, 0.076, 0.108), -0.86, 0.12),
        (2, 0.86, -0.047, 3.09, (0.212, 0.181, 0.173), 1.95, -0.28),
        (7, 1.36, -0.015, 4.12, 0.107, 0.47, -0.19),
    ]:
        visual(f'flora/rock_{index:02d}', (x, y, z), size, yaw, roll)
    # Low chips at the toe of the rubble and scattered up the dry side
    # of each bank. Keep the shallows and the squad's footsteps clear.
    for x, z in [
        (-2.02, 1.21),
        (-2.43, 1.56),
        (-1.71, 0.99),
        (0.38, 2.78),
        (1.84, 3.09),
        (2.54, 1.20),
        (1.26, 1.21),
        (1.45, 1.88),
        (-0.63, 1.09),
        (-1.38, 1.26),
        (-0.19, 1.32),
        (1.83, 0.56),
    ]:
        for _ in range(3):
            u, v = x + rng.uniform(-0.15, 0.18), z + rng.uniform(-0.11, 0.17)
            size = rng.uniform(0.022, 0.082)
            visual('flora/rock_06', (u, relief(u, v), v), (size, size * 0.58, size), rng.random() * 6)

    # Keep the tall fronds inside the right bank's existing camera box,
    # away from the character and the sight line along the stream.
    fern(frame, 2.62, 1.56, 0.58)
    for x, z, size, yaw in [
        (-0.37, 2.92, 0.258, 2.4),
        (-2.84, 1.93, 0.23, 3.1),
        (-1.08, 3.00, 0.44, 1.45),
        (-1.76, 1.34, 0.184, 0.37),
        (4.05, 5.55, 0.58, 2.05),
        (1.56, 7.98, 0.308, 4.04),
        (2.12, 4.97, 0.32, 0.8),
        (2.75, 1.28, 0.275, 2.6),
        (-2.16, -3.9, 0.49, 5.5),
    ]:
        visual('level/08/moss/papor1_', (x, relief(x, z) - 0.028, z), (size * 1.11, size * 0.59, size), yaw)
    for x, z, size, yaw in [
        (-0.50, 2.88, 0.209, 0.44),
        (-0.91, 3.42, 0.31, -1.09),
        (-1.68, 1.35, 0.249, -0.88),
        (1.34, 0.94, 0.125, 1.44),
        (1.17, 1.24, 0.087, 2.47),
        (1.55, 1.17, 0.116, 0.48),
        (1.46, 1.05, 0.158, 0.55),
        (1.35, 1.34, 0.151, 2.96),
        (-2.05, 1.42, 0.235, 1.47),
        (-0.54, 2.79, 0.21, 1.51),
        (3.81, 5.21, 0.56, -1.13),
        (4.37, 5.48, 0.51, -0.25),
    ]:
        visual('level/08/moss/papor1c_', (x, relief(x, z) - 0.012, z), (size * 1.15, size * 0.52, size), yaw)
    for x, z, size in [(5.04, 3.43, 0.93), (-3.60, 1.52, 0.49), (-3.21, -1.21, 0.56), (-1.42, 3.94, 0.37)]:
        visual('flora/bush_s_dead_004', (x, 0, z), size, rng.random() * 6)
