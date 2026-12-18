"""Left aisle, gallery and the near pair of carvings."""

from math import cos, dist, pi, sin, sqrt
from random import Random

from masonry import TILE, facing, pier_block
from mesh import add, cross, mul, sub, unit
from structure import EAVE, END, STONE, YAW, at, timber

TRUSS = 'level/chapel/truss'
ROOT = 'flora/bark_roots_static'
DECK = 'level/chapel/deck'
FRUITWOOD = 'level/chapel/fruitwood'


def arcades(model, rng):
    """Stair return, blind recesses and the passage to the steps."""

    def wall(point, length, height):
        profile = [(0, height), (length, height), (length, -0.15), (0, -0.15)]
        inner = [point(x, y, 0) for x, y in profile]
        back = [point(x, y, -0.14) for x, y in profile]
        model.face(STONE, inner, uv=[(x / TILE, -y / TILE) for x, y in profile])
        model.face(STONE, back[::-1], tile=TILE)
        for k in range(4):
            model.face(STONE, [back[k - 1], back[k], inner[k], inner[k - 1]])
        facing(model, point, profile, rng)

    # The wall under the landing hides the undersides of the treads. The
    # upper flight passes through the opening at the left of the return.
    wall(lambda s, h, p: at(-5.3 + s, h, 3.718 - p), 1.86, 2.15)
    wall(lambda s, h, p: at(-4.035 + s, h, 3.865 - p), 0.596, EAVE)
    wall(lambda s, h, p: at(-3.48 + p, h, 3.78 + s), 2.89, EAVE)
    wall(lambda s, h, p: at(-3.695 + p, h, 8.29 + s), END - 8.29, EAVE)

    # A single open arch admits the stair. Its two successors are set
    # against a continuous wall, with a much shallower reveal.
    def stone(d, lo, hi, width, depth):
        offset = rng.random(), rng.randrange(5) * 0.123
        pier_block(model, -3.49, d, lo, hi, width, offset, depth=depth)

    spring = 2.03
    centers = [6.45, 8.49, 10.74, END - 0.18]
    for d in centers:
        stone(d, -0.04, 0.212, 0.485, 0.55)
        for k in range(8):
            h = 0.212 + k * 0.222
            stone(d, h, h + 0.222, rng.uniform(0.39, 0.42), rng.uniform(0.43, 0.46))
        stone(d, 1.988, spring, 0.443, 0.485)
        # Keep a flat face across the 102 mm spandrel joint even after
        # cutting back both arrises, leaving a small reveal on each side.
        stone(d, spring, EAVE, 0.338, 0.196)

    for i, d in enumerate(centers[:-1]):
        half = (centers[i + 1] - d) / 2
        rise = (0.824, 0.746, 0.695)[i]

        def curve(a, depth):
            return d + half - (half - 0.226 + depth) * cos(a), spring + (rise + depth) * sin(a)

        def wedge(points, thickness):
            front, back = [[at(x, y, z) for z, y in points] for x in (-3.49 + thickness, -3.64)]
            shift = rng.random(), rng.random()
            model.face(STONE, front, tile=1.14, offset=shift)
            model.face(STONE, back[::-1], tile=1.14, offset=shift)
            for k in range(len(points)):
                model.face(STONE, [back[k - 1], back[k], front[k], front[k - 1]], tile=1.18, offset=shift)

        for k in range(13):
            a, b = k * pi / 13, (k + 1) * pi / 13
            cut = -0.028 if k == 6 else 0
            wedge(
                [curve(a, cut), curve(a, 0.175), curve(b, 0.175), curve(b, cut)],
                0.231 if k == 6 else rng.uniform(0.19, 0.207),
            )
            start, end = curve(a, 0.175), curve(b, 0.175)
            wedge([start, (start[0], EAVE), (end[0], EAVE), end], 0.158)


def landing(model, rng):
    """Splayed landing between the outer wall and the stairwell."""

    def beam(*args):
        timber(model, rng, *args)

    # The boarding runs back to the stone half wall, cut individually to
    # the diagonal cap. Keep the low edge above the top of the stone figure.
    def lip(t, h=0):
        return -5.3 + 1.626 * t, 1.842 + 0.271 * t + h, 2.119 + 0.859 * t

    for i in range(12):
        t = (i + 0.5) / 12
        x, y, d = lip(t, -0.038)
        # A steep set of steps comes through a hatch beside the outer wall.
        if i < 3:
            start = 3.348
            y += (2.18 - y) * (start - d) / (3.874 - d)
        else:
            # Keep even the outer corner of each square-cut board
            # seated behind the diagonal apron.
            start = d + rng.uniform(-0.012, 0.012)
        beam((x, y, start), (x, 2.18, 3.874), 0.133, 0.075, DECK)
        if i in (3, 5, 8, 11):
            beam((x, y - 0.077, d + 0.04), (x, 2.073, 3.81), 0.108, 0.109, TRUSS)
    beam(lip(0, -0.018), lip(1.018, -0.018), 0.11, 0.093, FRUITWOOD)
    beam(lip(0, 0.043), lip(1, 0.043), 0.068, 0.034, FRUITWOOD)
    beam((-5.29, 2.081, 3.85), (-3.695, 2.081, 3.85), 0.152, 0.155, TRUSS)
    beam((-3.745, 1.98, 2.926), (-3.565, 1.924, 3.684), 0.108, 0.138)
    beam((-3.597, 1.924, 3.666), (-2.77, 1.902, 4.02), 0.133, 0.128)
    beam((-3.546, 1.921, 3.684), (-3.508, 2.719, 3.865), 0.119)

    for x in (-5.254, -4.918):
        beam((x, -0.067, 3.239), (x, 1.94, 2.485), 0.051, 0.087, TRUSS)
    for i in range(10):
        y = 0.196 + i * 0.181
        d = 3.214 - y * 0.376
        beam((-5.298, y, d), (-4.882, y, d), 0.125, 0.045, DECK)

    # The timber foot is behind the left shoulder of the headless statue.
    # Its head leans out over the rail, where it is tied to the roof plate.
    foot, head = (-4.778, -0.145, 3.023), (-4.66, EAVE, 3.257)
    width, depth = 0.223, 0.205
    beam(foot, head, width, depth)
    beam((-4.69, 3.724, 3.254), (-3.656, 3.724, 3.254), 0.177, 0.181)
    beam((-4.701, 3.72, 3.24), (-5.276, 3.72, 3.24), 0.18)
    beam((-4.742, 3.135, 3.216), (-5.252, 3.74, 3.21), 0.095)
    beam((-4.769, 1.379, 3.116), (-4.679, 1.899, 2.457), 0.125)
    beam((-4.752, 1.42, 3.109), (-4.872, 1.868, 2.378), 0.108)
    beam((-4.771, 1.92, 3.14), (-4.756, 2.016, 3.14), 0.283, 0.261)
    beam((-4.68, 3.55, 3.243), (-4.68, 3.71, 3.243), 0.28, 0.263)

    # Split handrail with a low, deflected section. Each baluster still
    # meets the underside of its own length of rail except the broken stubs.
    def cap(t):
        return lip(t, 0.35 + 0.198 * t - 0.025 * sin(t * pi))

    stations = (0.019, 0.102, 0.185, 0.275, 0.354, 0.414, 0.516, 0.698, 0.757, 0.851, 0.903, 0.97)
    for i, t in enumerate(stations):
        h = 0.046 if i in (0, 11) else rng.uniform(0.027, 0.036)
        tip = lip(t, 0.117) if i == 7 else cap(t + rng.uniform(-0.01, 0.01))
        beam(lip(t), tip, h, h * 1.085)
    for i in range(3):
        beam(cap(i / 3), cap((i + 1) / 3), 0.075, 0.056, TRUSS)
    beam(cap(0.963), cap(1.002), 0.081, 0.062, TRUSS)
    beam(lip(0.945, 0.056), (-3.697, 2.084, 3.377), 0.073)

    # Narrow infill staves survive on the low side of the break.
    repairs = Random(541)
    for lo, hi in [(0.315, 0.318), (0.562, 0.558), (0.606, 0.616)]:
        timber(model, repairs, lip(lo), cap(hi), 0.029, 0.035)

    # Short returns tie the ladder to the diagonal sill on both sides.
    for x, y, d in ((-5.254, 1.824, 2.135), (-4.918, 1.889, 2.317)):
        timber(model, repairs, (x, y, d), (x, y, 2.554), 0.067, 0.085, TRUSS)

    # Dark, square oak pins sit just proud of the two rails.
    for t in (0.102, 0.275, 0.414, 0.516, 0.757, 0.851, 0.97):
        for (x, y, d), reach in ((lip(t, -0.018), 0.067), (cap(t), 0.049)):
            pin = (x + 0.467 * reach, y, d - 0.884 * reach)
            timber(model, repairs, (x, y, d), pin, 0.023, 0.023, FRUITWOOD)

    # Roots wrap the post before following the handrail down to the
    # underside of the gallery. Use continuous tapered bark on the strands.
    vines = Random(579)

    def smooth(path):
        # Ease each bend, preserving the ends where they pierce timber.
        bends = [
            tuple((a + 2 * b + c) / 4 for a, b, c in zip(prev, p, nxt))
            for prev, p, nxt in zip(path, path[1:], path[2:])
        ]
        return [path[0], *bends, path[-1]]

    def root(path, radius, angle):
        last = None
        v = angle
        across = cos(angle), 0, sin(angle)
        axes = [unit(sub(b, a)) for a, b in zip(path, path[1:])]
        bends = [unit(add(a, b)) for a, b in zip(axes, axes[1:])]
        tangents = [axes[0], *bends, axes[-1]]
        for i, (p, axis) in enumerate(zip(path, tangents)):
            # Carry the section around the bend. A level cut on an inclined
            # root collapses one side and shears the tangent-space bark.
            side = unit(cross(axis, across))
            across = cross(side, axis)
            r = radius * (1 - 0.92 * i / (len(path) - 1))
            ring = [
                at(*add(p, mul(direction, size)))
                for direction, size in ((across, r), (side, r), (across, -r), (side, -r))
            ]
            # The 512 × 1024 bark runs vertically. Sample by arc length
            # and taper the strip to the actual edge width at each ring.
            if i:
                v += dist(path[i - 1], path[i]) / 1.2
            width = sqrt(2) * r / 0.6
            uv = [(angle + (k - 2) * width, v) for k in range(5)]
            if last:
                old, previous = last
                # At a sharp bend the two halves need distinct tangents.
                sharp = dist(tangents[i - 1], axis) > 0.3
                for k in range(4):
                    quad = [old[k - 1], old[k], ring[k], ring[k - 1]]
                    st = [previous[k], previous[k + 1], uv[k + 1], uv[k]]
                    if sharp:
                        model.tiled_face(ROOT, quad[:3], st[:3])
                        model.tiled_face(ROOT, [quad[0], *quad[2:]], [st[0], *st[2:]])
                    else:
                        model.tiled_face(ROOT, quad, st)
            last = ring, uv

    for i in range(11):
        x, y, d = cap(vines.uniform(0.69, 0.859))
        # Follow the square post under the collar, then ease out to the rail.
        # Its near-vertical section is aligned to the world axes.
        path = []
        a = -0.56 + 0.72 * sin(i * 2.25)
        for j in range(14, -1, -1):
            h = 3.68 - 0.067 * j
            center = add(foot, mul(sub(head, foot), (h - foot[1]) / (head[1] - foot[1])))
            r = 0.005 + 0.5 / max(abs(cos(a - YAW)) / width, abs(sin(a - YAW)) / depth)
            path.append(add(center, (r * cos(a), 0, r * sin(a))))
            if j:
                a += vines.uniform(0.18, 0.42) * (-1 if i % 2 else 1)
        path.reverse()
        u, h, z = path[-1]
        for t, fall in ((0.09, 0.35), (0.36, 0.68), (0.68, 0.94), (1, 1)):
            path.append((u + t * (x - u), h + fall * (y - h), z + t * (d - z)))
        root(smooth(path), vines.uniform(0.005, 0.012), vines.random())

    tendrils = Random(863)
    for i in range(71):
        if i < 19:
            x, y, d = lip(vines.uniform(0.412, 0.59))
            length = vines.uniform(0.35, 0.97)
        else:
            # The longest roots skirt the left shoulder of the stone figure.
            t = vines.gauss(0.759, 0.036)
            x, y, d = cap(t)
            length = vines.uniform(0.35, 1.77 if t < 0.743 else 0.816)
        # On the upper rail, some strands emerge from behind the cap,
        # turn over the worn edge, then fall with the rest of the bundle.
        if i >= 19 and i % 4 == 0:
            path = [
                (x - 0.011, y + 0.009, d + 0.025),
                (x, y + 0.041, d),
                (x + 0.014, y + 0.041, d - 0.029),
                (x + 0.023, y + 0.013, d - 0.047),
            ]
        else:
            path = [(x, y, d)]
        forks = []
        for j in range(1, 18):
            x += vines.uniform(-0.029, 0.031)
            d += vines.uniform(-0.027, 0.029) - (0.051 if j <= 2 else 0)
            h = y - length * j / 17
            path.append((x, h, d))
            if j in (5, 9, 13) and vines.random() < 0.38:
                forks.append((len(path) - 1, vines.choice([-1, 1]), vines.random()))
        path = smooth(path)
        # Reattach forks after easing the parent so no twigs float.
        for j, side, angle in forks:
            x, h, d = path[j]
            reach = side * tendrils.uniform(0.045, 0.102)
            drop = tendrils.uniform(0.123, 0.225)
            root(
                smooth(
                    [
                        (x, h, d),
                        (x + 0.62 * reach, h - 0.34 * drop, d - 0.03),
                        (x + 0.94 * reach, h - 0.67 * drop, d - 0.017),
                        (x + reach, h - drop, d - 0.052),
                    ]
                ),
                0.0031,
                angle,
            )
        root(path, vines.uniform(0.0035, 0.009), vines.random())


def gallery(model, visual, rng):
    arcades(model, Random(917))
    landing(model, rng)

    def beam(*args):
        timber(model, rng, *args)

    # House each tread end 14 mm into its stringer. The outside
    # stringer clears the projecting stone pier halfway down the flight.
    left, right = -4.96, -4.18
    deck, first, run = 2.22, 3.995, 0.24
    rise = deck / 13

    def step(d):
        return deck - 0.04 - (1 + (d - first) / run) * rise

    for x in (left, right):
        beam((x, step(3.82), 3.82), (x, step(6.72), 6.72), 0.128, 0.221)
    for i in range(12):
        d = first + i * run
        y = step(d)
        beam((left + 0.05, y, d), (right - 0.05, y, d), 0.241, 0.081, DECK)
        if i in (0, 5, 11):
            beam((-4.189, y - 0.14, d), (-4.189, y + 0.59, d), 0.083)
    beam((-4.189, 2.658, 3.9), (-4.189, 0.681, 6.67), 0.081)

    visual('level/05/totem_wooden', (-1.677, -1.074, 2.00), (0.565, 0.603, 0.546), -1.773, -0.09)
    visual('level/05/totem_3_big', (-3.145, -0.098, 2.136), (0.667, 0.673, 0.64), 0.54, 0.036)

    # A slatted fruit crate propped on rubble in front of the gallery post.
    visual('flora/rock_02', (-2.56, 0.121, 0.76), (0.169, 0.311, 0.187), 1.07)

    def slat(a, b, w, h):
        def point(u, y, z):
            u, y, z = 0.434 * u, 0.538 * y, 0.454 * z
            # One stile has slipped on the rubble, racking the nailed frame.
            y += 0.098 * u
            y, z = 0.964 * y - 0.267 * z, 0.267 * y + 0.964 * z
            return (
                -2.512 + 0.953 * u - 0.303 * z,
                0.588 + y,
                0.771 + 0.303 * u + 0.953 * z,
            )

        model.beam(
            FRUITWOOD, point(*a), point(*b), w * 0.45, h * 0.45, tile=1.1, offset=(rng.random(), rng.random())
        )

    for x in (-0.19, 0.19):
        for z in (-0.106, 0.106):
            slat((x, 0, z), (x, 0.74, z), 0.036, 0.043)
        for h in (0.05, 0.36, 0.686):
            slat((x, h, -0.132), (x, h, 0.132), 0.032, 0.084)
    for z in (-0.121, 0.121):
        for i in range(6):
            x = -0.165 + 0.066 * i
            # Leave a narrow sliver of light behind the broken stave.
            if z > 0 and i == 1:
                x += 0.014
            # A broken stave still hangs from the upper batten.
            bottom = 0.491 if z < 0 and i == 2 else 0
            slat((x, bottom, z), (x, 0.736, z), 0.038, 0.019)
        for h in (0.048, 0.555):
            slat((-0.206, h, z * 1.19), (0.206, h, z * 1.19), 0.035, 0.061)
