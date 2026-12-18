"""Fort carvings, a bracketed torch and a fire among fallen stones."""

from math import cos, dist, pi, sin

from ground import relief
from wood import cut_uv
from mesh import add, cross, mul, sub, unit
from structure import LEAD, OAK, YAW, at, blade_uv, timber

# World coordinates. Keep the particles on their fixtures as they move.
BONFIRE = (3.05, 0.036, 4.54)
FIRE_LIGHT = (3.025, 0.51, 4.34)
TORCH_MOUNT = at(2.76, 2.035, 9.485)
TORCH_SCALE = 0.62
TORCH_YAW = -(YAW + pi / 4)
# The wall_group_torch_emit socket is 1.04 m up and 0.57 m out
# from the mounting plate before scaling.
TORCH_HEAD = add(TORCH_MOUNT, mul((0.57 * sin(TORCH_YAW), 1.04, -0.57 * cos(TORCH_YAW)), TORCH_SCALE))
# The small torch sprite includes a lower fringe. Pull it up into the
# cup without raising the bracket or the native light-emitter mesh.
TORCH_FLAME = add(TORCH_HEAD, (0, 0.058, 0))
TORCH_LIGHT = at(2.48, 2.88, 9.13)


def log(model, rng, start, end, radius):
    """Tapered, charred firewood with a splintered end and exposed end grain."""
    axis = unit(sub(end, start))
    right = unit(cross(axis, (0, 1, 0)))
    up = cross(axis, right)
    heart = add(mul(add(start, end), 0.5), mul(right, radius * 0.31))
    a, mid, b, grain = [], [], [], []
    seed = int(start[0] * 10)
    center = cut_uv(seed, 0.5, 0.5)
    for i in range(9):
        angle = 2 * pi * i / 9
        spoke = add(mul(right, cos(angle)), mul(up, sin(angle)))
        r = radius * rng.uniform(0.87, 1.12)
        spoke = mul(spoke, r)
        span = r / (2.3 * radius)
        grain.append(cut_uv(seed, 0.5 + span * cos(angle), 0.5 + span * sin(angle)))
        a.append(add(start, spoke))
        mid.append(add(heart, mul(spoke, rng.uniform(0.72, 0.96))))
        b.append(add(add(end, mul(axis, rng.uniform(-0.027, 0.024))), mul(spoke, 0.74)))
    model.face(LEAD, a[::-1], tile=0.53)

    # Run the burnt bark continuously around the log. Put its single
    # seam on the underside, where the second spoke is below grade.
    def bark(p, spoke):
        along = sum(x * y for x, y in zip(sub(p, start), axis))
        return 0.13 * seed + along / 0.83, 0.84 + 2 * pi * radius * spoke / (9 * 0.83)

    for i in range(9):
        # A splintered rim is not planar. Fan the grain from its heart so
        # that no triangle folds back over a shorter splinter.
        model.face(OAK, [end, b[i - 1], b[i]], uv=[center, grain[i - 1], grain[i]])
        j = (i - 3) % 9
        for u, v in [(a, mid), (mid, b)]:
            face = [u[i], v[i], v[i - 1], u[i - 1]]
            uv = [bark(p, spoke) for p, spoke in zip(face, (j + 1, j + 1, j, j))]
            model.tiled_face(LEAD, face, uv)


def embers(model, rng):
    """Cinders spilling out of the fire bed. A few have a glowing cut face."""
    for _ in range(54):
        angle = rng.uniform(0, 2 * pi)
        # Spent flakes taper off on the soil outside the fire bed.
        radius = rng.uniform(0.084, 0.402)
        x = BONFIRE[0] + cos(angle) * radius
        z = BONFIRE[2] + sin(angle) * radius
        h = relief(x, z)
        size = rng.uniform(0.01, 0.044) * (1.25 - radius * 1.46)
        base, top = [], []
        for i in range(5):
            a = angle + i * 2 * pi / 5
            dx, dz = size * cos(a), 0.77 * size * sin(a)
            base.append((x + dx, h - 0.012, z + dz))
            top.append((x + dx * 0.6, h + size * rng.uniform(0.34, 0.89), z + dz * 0.72))
        # The hot fracture is the broken upper face of the cinder.
        # Keep the sides and the outlying chips carbon black.
        hot = rng.choice(('level/chapel/amber', 'level/chapel/ruby')) if radius < 0.296 else LEAD
        for i in range(5):
            material = hot if i == 0 or (radius < 0.20 and i == 4) else LEAD
            model.face(material, [(x, h + 0.82 * size, z), top[i], top[i - 1]])
            model.face(LEAD, [base[i - 1], top[i - 1], top[i], base[i]])


def sconce(model, visual, rng):
    # A riveted iron strap along the post supports the stock torch. A knee
    # brace transfers the load of the fire cup back to its lower fastening.
    iron = 'tiled/metal/metal_rust_02'
    timber(model, rng, (2.79, 1.97, 9.478), (2.79, 2.64, 9.478), 0.132, 0.04, iron)
    for y in (2.015, 2.59):
        timber(model, rng, (2.67, y, 9.6), (2.91, y, 9.6), 0.265, 0.049, iron)
        for u in (2.75, 2.83):
            timber(model, rng, (u, y, 9.46), (u, y, 9.44), 0.022, 0.022, iron)
    socket = add(TORCH_HEAD, (0, -0.132, 0))
    model.beam(iron, at(2.78, socket[1], 9.48), socket, 0.045, 0.044)
    model.beam(iron, at(2.78, 2.085, 9.48), socket, 0.037)
    visual('props/light/wall_group_torch_emit', TORCH_MOUNT, TORCH_SCALE, TORCH_YAW)
    # Hammer the iron into a shallow collar around the stock basket.
    # Roll its rim, then return the inside face to the bottom edge.
    prior = None
    v = 0.14
    for radius, y in [
        (0.038, -0.065),
        (0.049, -0.057),
        (0.077, -0.024),
        (0.085, 0.015),
        (0.095, 0.057),
        (0.102, 0.062),
        (0.102, 0.075),
        (0.087, 0.079),
        (0.078, 0.027),
        (0.066, -0.022),
        (0.028, -0.065),
        (0.038, -0.065),
    ]:
        ring = []
        for i in range(10):
            # One crushed spot on the exposed lip and a smaller kink
            # opposite it. Carry both dents through to the inner face.
            dent = {7: 0.008, 2: 0.003}.get(i, 0) * max(0, y / 0.079)
            r = radius - dent
            ring.append(add(socket, (r * cos(i * pi / 5), y - dent, r * sin(i * pi / 5))))
        if prior:
            # One continuous turn of rust around the bowl, with the
            # only break in the worn surface hidden under the socket.
            t = v + dist(prior[0], ring[0]) / 0.64
            for i in range(10):
                u, w = i / 10, (i + 1) / 10
                quad = [prior[i - 1], ring[i - 1], ring[i], prior[i]]
                model.tiled_face(iron, quad, [(u, v), (u, t), (w, t), (w, v)])
            v = t
        prior = ring


def bracken(model, rng, x, z, height, spread, turn):
    # Unfurl the two native leaf textures in a spiral around a single crown.
    # Outer leaves bend further down towards the bank and sweep a wider arc.
    base = (x, relief(x, z) - 0.033, z)
    for i in range(9):
        angle = turn + i * 2.4
        reach = spread * (0.18 + i * 0.069)
        rise = height * (1 - i * 0.09)
        side = (sin(angle), 0, -cos(angle))
        width = spread * rng.uniform(0.204, 0.246)
        prior = None
        for j in range(7):
            t = j / 6
            center = add(
                base, (reach * t * cos(angle), rise * t + reach * t * (1 - t), reach * t * sin(angle))
            )
            u = 0.956 - (0.014 if i % 2 else 0.002) * t
            v = 0.75 + (0.25 if i % 2 == 0 else -0.25) * t
            row = []
            for k in (-1, 0, 1):
                point = add(center, mul(side, k * width))
                point = add(point, (0, -abs(k) * width * 0.19, 0))
                row.append((point, blade_uv(u, k, v)))
            if prior:
                for k in (0, 1):
                    points, uv = zip(prior[k], row[k], row[k + 1], prior[k + 1])
                    model.face('level/chapel/bracken', points, uv=uv)
            prior = row


def moss(model, rng, x, z, width, height):
    """Mounds of moss root in the gravel where the stones meet the bank."""
    center = (x, relief(x, z) + height, z)
    rim = []
    for i in range(9):
        angle = i * 2 * pi / 9
        r = width * rng.uniform(0.78, 1.18)
        u, v = x + r * cos(angle), z + r * 0.62 * sin(angle)
        rim.append((u, relief(u, v) - 0.021, v))
    for i in range(9):
        tri = (center, rim[i], rim[i - 1])
        model.face('flora/moss_tile', tri, uv=[(u / 1.6, -v / 1.6) for u, _, v in tri])


def hearth(model, visual, rng):
    # The wooden carving tips towards the lit post. Bury its circular plinth
    # and keep the stone figure behind the embers, clear of the firewood.
    visual('level/05/totem_wooden', (4.235, -0.48, 6.95), (0.548, 0.54, 0.56), -2.57, 0.22)
    visual('level/05/totem_2_medium', (2.974, -0.216, 5.15), (0.61, 0.648, 0.66), -0.33, -0.20)
    visual('props/light/bonefire_02_on', (BONFIRE[0], -0.008, BONFIRE[2]), 0.63)
    # Two half-buried logs edge the coals. Keep the flames clear between them.
    log(model, rng, (3.068, 0.042, 4.171), (2.681, 0.048, 4.298), 0.058)
    log(model, rng, (3.343, 0.039, 4.716), (3.77, 0.038, 4.698), 0.067)
    embers(model, rng)
    sconce(model, visual, rng)

    # Overlapping shoulders of fallen stone form a bank around the footing.
    visual('flora/rock_01', (4.11, 0.108, 4.43), (0.192, 0.254, 0.184), 0.44)
    visual('flora/rock_05', (4.435, 0.192, 4.19), (0.476, 0.372, 0.413), -0.43, -0.12)
    visual('flora/rock_02', (4.78, 0.123, 4.59), (0.213, 0.302, 0.177), 2.42, 0.09)
    visual('flora/rock_03', (5.06, 0.11, 4.69), (0.237, 0.41, 0.287), 0.88, 0.16)
    visual('flora/rock_02', (4.22, 0.022, 4.16), (0.12, 0.129, 0.103), -0.65, 0.12)
    for x, z, size in [
        (3.87, 4.23, 0.108),
        (3.96, 4.05, 0.072),
        (4.11, 3.97, 0.051),
        (4.44, 3.97, 0.077),
        (4.71, 3.89, 0.11),
        (4.91, 4.08, 0.14),
        (4.48, 4.96, 0.15),
        (4.08, 6.58, 0.11),
        (3.93, 6.76, 0.14),
        (2.72, 4.93, 0.064),
        (2.66, 5.08, 0.09),
    ]:
        visual('flora/rock_06', (x, relief(x, z) + 0.016, z), size, rng.random() * 2 * pi)
    for x, z, radius, height in [
        (3.99, 4.12, 0.164, 0.045),
        (4.11, 4.07, 0.117, 0.049),
        (4.27, 4.04, 0.227, 0.082),
        (4.47, 3.99, 0.215, 0.063),
        (4.77, 3.92, 0.209, 0.064),
        (4.95, 4.05, 0.162, 0.089),
    ]:
        moss(model, rng, x, z, radius, height)
    visual('flora/bush_s_dead_007', (4.16, -0.02, 4.05), (0.17, 0.11, 0.13), -1.32, 0.27)
    visual('flora/bush_s_dead_007', (4.85, -0.02, 4.08), (0.254, 0.181, 0.191), 1.89, -0.19)
    for x, z, height, spread, turn in [
        (4.06, 5.65, 1.18, 1.21, 1.08),
        (2.54, 5.86, 0.75, 0.84, 1.84),
        (2.65, 1.36, 0.444, 0.69, 1.12),
        (3.21, 1.47, 0.356, 0.65, 0.53),
    ]:
        bracken(model, rng, x, z, height, spread, turn)
