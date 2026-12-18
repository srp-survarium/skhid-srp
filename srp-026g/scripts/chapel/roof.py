"""Timber trusses, a pitched plank roof and the lower roof over the gallery."""

from math import dist, hypot, sin, cos, pi
from random import Random

from mesh import add, cross, mul, sub, unit
from wood import cut_uv, grain

from structure import timber, at, WALL, END, PEAK, EAVE, BOARDS, LEAD, YAW

SLOPE = (PEAK - EAVE) / WALL
RUN = hypot(1, SLOPE)
TRUSSES = (-3.75, -0.15, 4.02, 6.94, 9.60, END - 0.19)
POST = 2.79
IRON = 'tiled/metal/metal_rust'
PLANK = 'level/chapel/deck'
OAK = 'level/chapel/truss'


def height(x):
    return PEAK - SLOPE * abs(x)


def sheathing(model, rng, side, a, b, start, end, *, broken_start=False, broken_end=False):
    """One solid plank. Its cut ends, edges and grain follow the slope of the rafter.

    Split each open end along the grain. The top and underside of each
    broken board share the jagged profile of the cut.
    """
    # A shallow V joint catches the light from below, with no gaps
    # through to the sky. The split ends use their existing six strips.
    if broken_start or broken_end:
        stations = [a + (b - a) * j / 6 for j in range(7)]
    else:
        stations = [a, a + 0.008, b - 0.008, b]
    count = len(stations) - 1
    row = rng.randrange(9)
    lo, hi, repeat = grain(PLANK, row, (b - a) * RUN)
    u = rng.random()

    # Unwrap the underside along the little bevel on either side.
    # The upper lip is longer than the lower lip on a pitched roof.
    rise = 0.003 + 0.005 * u
    lip = stations[1] - a
    first = hypot(lip, lip * SLOPE + rise)
    last = hypot(lip, lip * SLOPE - rise)
    width = first + (b - a - 2 * lip) * RUN + last

    def section(x, bevel):
        lo = start - rng.uniform(0, 0.24) if broken_start else start
        hi = end + rng.uniform(0, 0.24) if broken_end else end
        base = 0.123 + rise if bevel else 0.123
        return [(side * x, height(x) + h, d) for h, d in [(base, lo), (base, hi), (0.194, hi), (0.194, lo)]]

    def broad(x, y, z):
        return u + (z - start) / repeat, lo + (hi - lo) * (abs(x) - a) / (b - a)

    def underside(x, y, z):
        x = abs(x)
        if x == a:
            v = lo
        elif x == b:
            v = hi
        else:
            v = lo + (hi - lo) * (first + (x - a - lip) * RUN) / width
        return u + (z - start) / repeat, v

    def edge(x, y, z):
        return u + (z - start) / repeat, (lo + hi) / 2 + (y - height(x) - 0.1585) / repeat

    def cut(x, y, z):
        # Carry the end grain continuously across the six splinters.
        # Rotate the vertical cut into the local plane of the end grain.
        t = (y - height(x) - 0.1585) / ((b - a) * RUN**2)
        return cut_uv(row, (abs(x) - a) / (b - a) - SLOPE * t, 0.5 + t)

    def face(p, texture, material=PLANK):
        if side < 0:
            p = p[::-1]
        model.face(material, [at(*xyz) for xyz in p], uv=[texture(*xyz) for xyz in p])

    def fracture(p):
        # A long split runs along the grain. Projecting it all onto the
        # end of the board would smear the rings down the splinter.
        if abs(p[2][2] - p[0][2]) > (b - a) * RUN / count:
            face(p, edge)
        else:
            face(p, cut, OAK)

    left = section(a, True)
    for i in range(count):
        right = section(stations[i + 1], i == count - 1)
        face([left[0], right[0], right[1], left[1]], underside)
        face([left[3], left[2], right[2], right[3]], broad)
        fracture([left[0], left[3], right[3], right[0]])
        fracture([left[1], right[1], right[2], left[2]])
        if i == 0:
            face([left[0], left[1], left[2], left[3]], edge)
        if i == count - 1:
            face(right[::-1], edge)
        left = right


def hewn(model, rng, start, end, width, depth, *, break_at=None):
    """Split edges and worn arrises of the heavier oak members."""
    start, end = at(*start), at(*end)
    length = dist(start, end)
    axis = unit(sub(end, start))
    right = unit(cross(axis, (0, 1, 0) if abs(axis[1]) < 0.99 else (sin(YAW), 0, cos(YAW))))
    up = cross(axis, right)
    # The oak texture has a band of cut ends, then individual long strips.
    # A beam should show one grain along its length, even over a bend.
    row = rng.randrange(1, 7)
    u = rng.random()
    bow = rng.uniform(-0.027, 0.013)
    n = max(2, round(length / 0.9))

    def section(t):
        center = add(add(start, mul(axis, t * length)), mul(up, bow * 4 * t * (1 - t)))
        ring = []
        for i, (r, h) in enumerate([(1, 1), (-1, 1), (-1, -1), (1, -1)]):
            w = width / 2 - rng.uniform(0, 0.005)
            d = depth / 2 - rng.uniform(0, 0.004)
            cut = rng.uniform(0.005, 0.018)
            pair = [(w, d - cut), (w - cut, d)]
            for a, b in pair[:: 1 if i % 2 == 0 else -1]:
                ring.append(add(center, add(mul(right, r * a), mul(up, h * b))))
        return ring

    def cap(points, origin, seed):

        def project(p, axis, size):
            return 0.5 + sum(x * y for x, y in zip(sub(p, origin), axis)) / size

        # A thin batten takes a thin slice of the log. Keep the rings round.
        scale = max(width, depth)
        uv = [cut_uv(seed, project(p, right, scale), project(p, up, scale)) for p in points]
        model.face(OAK, points, uv=uv)

    # Select a different strip for each side. Its worn bevel continues
    # onto the same grain instead of restarting on the next atlas row.
    strips = [grain(OAK, row + 2 * k, size) for k, size in enumerate((depth, width, depth, width))]

    def strip_uv(ring, t):
        uv = []
        for i, (lo, hi, repeat) in enumerate(strips):
            # Unwrap the actual profile. The width of each bevel changes
            # along the shaft, so a fixed UV width would stretch the grain.
            k = i * 2
            broad = dist(ring[k - 1], ring[k])
            bevel = dist(ring[k], ring[k + 1])
            v = lo + (hi - lo) * bevel / (broad + bevel)
            x = u + length * t / repeat
            uv.extend([((x, v), (x, hi)), ((x, lo), (x, v))])
        return uv

    def profiles():
        # A long chip taken out of an arris. Keep its two shoulders
        # on the old edge so it fades back into undamaged wood.
        damage = Random(u)
        gouge = damage.randrange(n) if width >= 0.16 and length > 1.8 else None
        left = section(0)
        yield 0, left
        for j in range(n):
            right = section((j + 1) / n)
            if j == gouge:
                k = damage.randrange(4) * 2
                for pos in (0.18, damage.uniform(0.37, 0.62), 0.82):
                    ring = [add(mul(a, 1 - pos), mul(b, pos)) for a, b in zip(left, right)]
                    if 0.3 < pos < 0.7:
                        for i, adjacent in ((k, k - 1), (k + 1, (k + 2) % 8)):
                            inward = unit(sub(ring[adjacent], ring[i]))
                            ring[i] = add(ring[i], mul(inward, damage.uniform(0.018, 0.033)))
                    yield (j + pos) / n, ring
            yield (j + 1) / n, right
            left = right

    rings = profiles()
    previous, old = next(rings)
    old_uv = strip_uv(old, 0)
    cap(old[::-1], start, int(rng.random() * 7))
    for t, new in rings:
        new_uv = strip_uv(new, t)
        gap = break_at is not None and previous * length <= break_at < t * length
        previous = t
        if gap:
            # Exposed cuts on both sides of the break.
            for ring in (old, new[::-1]):
                center = tuple(sum(axis) / len(ring) for axis in zip(*ring))
                cap(ring, center, row)
            old, old_uv = new, new_uv
            continue
        for k in range(8):
            model.face(
                OAK,
                [old[k], new[k], new[k - 1], old[k - 1]],
                uv=[old_uv[k][0], new_uv[k][0], new_uv[k][1], old_uv[k][1]],
            )
        old, old_uv = new, new_uv
    cap(old, end, int(rng.random() * 7))


def roof(model, rng):
    joinery = Random(53)
    smith = Random(128)

    def iron(a, b, w, h):
        timber(model, smith, a, b, w, h, IRON)

    def beam(a, b, w, h=None, wood=OAK):
        if wood == OAK and w >= 0.12 and dist(a, b) > 0.42:
            hewn(model, joinery, a, b, w, h or w)
        else:
            timber(model, rng, a, b, w, h, wood)

    # The eave plates seat the rafters on the stone walls. The two
    # intermediate purlins sit on the principal rafters, below the common ones.
    beam((0, PEAK, -4.16), (0, PEAK, END + 0.18), 0.17, 0.39, LEAD)
    for side in (-1, 1):
        for run in (1.63, WALL):
            x = side * run
            y = height(x) - 0.101
            beam((x, y, -4.14), (x, y, END + 0.16), 0.124, 0.166)
        # The right plate has lost the section at d=6.2 in the open bay.
        x = side * POST
        hewn(
            model,
            joinery,
            (x, 3.825, -4.06),
            (x, 3.825, END + 0.05),
            0.195,
            0.221,
            break_at=6.2 + 4.06 if side > 0 else None,
        )
    for index, d in enumerate(TRUSSES):
        # Leave room for the iron saddle above the stone rim of the rose.
        tie = (3.85, 3.82, 3.86, 4.01, 4.02, 4.36)[index]
        # King posts, paired struts and a wrought strap beneath each joint.
        # A replacement post at the breach stands inside the old plate.
        right_post = 2.39 if index == 3 else POST
        beam((-POST - 0.08, tie, d), (right_post + 0.08, tie, d), 0.225, 0.238)
        beam((0, tie - 0.09, d), (0, PEAK - 0.12, d), 0.162, 0.183)
        # A short collar and two braces mortised into the king post.
        beam((-1.03, 5.34, d), (1.03, 5.34, d), 0.107, 0.123)
        for side in (-1, 1):
            beam((side * 0.058, 4.91, d), (side * 0.46, 5.335, d), 0.081)
            beam((side * 0.035, 5.33, d - 0.045), (side * 0.035, 5.33, d - 0.129), 0.033, 0.033, LEAD)
        for side in (-1, 1):
            rail = side * POST
            x = right_post if side > 0 else rail
            # Plant the replacement clear of the stones around the fire.
            # Its slight lean carries the knees back under the original tie.
            foot = d - 0.35 if x != rail else d
            knee = d - 0.12 if x != rail else d
            beam((x, -0.12, foot), (x, height(x) - 0.182, d), 0.212, 0.222)
            beam((x, 3.69, d), (x, 3.85, d), 0.276, 0.292)
            beam((x, tie - 1.11, knee), (x - side * 0.965, tie, d), 0.146, 0.146)
            # The principal projects a little past the replacement post.
            toe = 2.63 if x != rail else rail
            beam((toe, height(toe) - 0.232, d), (0, PEAK - 0.232, d), 0.172, 0.202)
            # Diagonals stop at the underside of the pitched principal.
            beam((side * 0.17, tie + 0.05, d), (side * 1.55, height(1.55) - 0.267, d), 0.113, 0.13)
            for direction in (-1, 1):
                seat = d + direction * 1.09
                if not -4 < seat < END or (d == 4.02 and side < 0 and direction < 0):
                    continue
                if x != rail and direction < 0:
                    beam((x, 3.15, knee), (rail, 3.79, d - 0.06), 0.123, 0.131)
                else:
                    # A steeper knee on the left keeps the edge of the
                    # upper shaft clear all the way to the arcade.
                    if d == 9.60 and side < 0 and direction < 0:
                        seat = d - 0.79
                    beam((x, 2.73, knee), (rail, 3.79, seat), 0.123, 0.131)
            for x0 in (side * 0.057, x - side * 0.29):
                # Lay the broad side of the iron against the timber.
                beam((x0 - 0.026, tie, d - 0.113), (x0 + 0.026, tie, d - 0.113), 0.021, 0.229, IRON)
                for dy in (-0.053, 0.058):
                    beam((x0, tie + dy, d - 0.119), (x0, tie + dy, d - 0.143), 0.024, 0.024, IRON)
                iron((x0 - 0.026, tie, d + 0.113), (x0 + 0.026, tie, d + 0.113), 0.021, 0.229)
                if abs(x0) > 2:
                    iron((x0, tie - 0.113, d - 0.123), (x0, tie - 0.113, d + 0.123), 0.052, 0.024)
            # Turn the paired straps inwards to meet the narrower king post.
            for face in (-1, 1):
                iron(
                    (side * 0.057, tie + 0.105, d + face * 0.113),
                    (side * 0.057, tie + 0.235, d + face * 0.086),
                    0.047,
                    0.019,
                )
            x = side * 0.057
            iron((x, tie + 0.192, d - 0.111), (x, tie + 0.192, d + 0.111), 0.026, 0.026)
        beam((-0.113, tie - 0.115, d), (0.113, tie - 0.115, d), 0.228, 0.032, IRON)

    # The two dropped common rafters in the last bay survive as stubs.
    # Deck strips over the breach still bear on the framing to either side.
    depths = [-4.045]
    for a, b, n in zip(TRUSSES, TRUSSES[1:], (6, 7, 5, 4, 5)):
        depths.extend(a + (b - a) * i / n for i in range(n))
    depths.append(TRUSSES[-1])
    for side in (-1, 1):
        for d in depths:
            if side == 1 and 0.4 < d < 0.5:
                # The eave end snapped away above the gallery.
                beam((0, PEAK + 0.04, d), (2.90, height(2.90) + 0.02, d), 0.082, 0.144)
                continue
            if side == 1 and d == TRUSSES[3]:
                # A slim rafter survives above the break. Its foot has
                # slid along the wall plate toward the next bay.
                beam((WALL + 0.14, height(WALL + 0.14) + 0.018, d - 0.294), (0, PEAK + 0.04, d), 0.052, 0.093)
                continue
            if side == 1 and 10.77 < d < 11.6:
                stub = 3.21 if d < 11 else 3.39
                x = 1.17 if d < 11 else 0.87
                beam(
                    (WALL + 0.14, height(WALL + 0.14) + 0.04, d),
                    (stub, height(stub) - 0.07, d + 0.06),
                    0.095,
                    0.131,
                )
                beam((0, PEAK + 0.04, d), (x, height(x) - 0.008, d - 0.07), 0.085, 0.119)
                continue
            if side == 1 and 7.45 < d < 7.8:
                # The foot is still lodged in its seat on the wall plate.
                beam(
                    (WALL + 0.14, height(WALL + 0.14) + 0.04, d),
                    (2.36, height(2.36) - 0.16, d + 0.085),
                    0.094,
                    0.126,
                )
                continue
            beam((side * (WALL + 0.14), height(WALL + 0.14) + 0.04, d), (0, PEAK + 0.04, d), 0.082, 0.144)

        # Butt joints occur over a rafter. Keep realistic thin seams between
        # undamaged boards, even when viewed from straight underneath.
        count = 24
        for i in range(count):
            a = 3.82 * i / count
            b = 3.82 * (i + 1) / count

            def span(p, q, **broken):
                sheathing(model, rng, side, a, b, p, q, **broken)

            span(-4.145, -0.15)
            if side == 1 and i in (5, 10, 11, 13, 14, 15, 16, 18, 19, 20):
                # Small wind tear above the gallery, through which light
                # falls on the near carved figure and the stone return.
                # The narrow upper crack and the three lower breaks
                # leave the stone carving in shade, unlike the taller one.
                split = {5: 0.78, 10: 0.79, 11: 0.69, 13: 0.37, 14: 0.34}
                span(-0.15, split.get(i, rng.uniform(-0.02, 0.17)), broken_end=True)
                lip = rng.uniform(2.15, 2.55) if i < 17 else rng.uniform(0.94, 1.17)
                span(1.47 if i == 5 else lip, 4.02, broken_start=True)
            else:
                span(-0.15, 4.02)
            if side == 1:
                if i in (0, 22, 23):
                    span(4.02, 9.60)
                    span(9.60, END + 0.22)
                else:
                    # An irregular shelf of broken decking divides two openings.
                    lo = 5.29 + 0.007 * (i - 12) ** 2 + rng.uniform(-0.64, 0.61)
                    if i in (9, 10, 11, 12, 13):
                        lo = rng.uniform(7.86, 9.35)
                    elif 14 <= i <= 17:
                        # Stagger the torn ends over the replacement post.
                        # They shade the tie up to its iron strap and leave
                        # a long opening above the wall plate.
                        lo = (7.47, 7.07, 6.93, 6.53)[i - 14]
                    elif i in (1, 2, 3):
                        lo += 0.97
                    span(4.02, lo, broken_end=True)
                    if 9 <= i <= 20:
                        hi = rng.uniform(12.32, 12.67)
                    else:
                        hi = 11.94 - 0.006 * (i - 11) ** 2 + rng.uniform(-0.55, 0.45)
                    # Only the middle of the opening runs all the way
                    # to the gable. Sides shade the lancets and door.
                    if 5 <= i <= 8:
                        hi = 11.27
                    elif i == 9:
                        hi = 11.84
                    elif 15 <= i <= 17:
                        hi = 11.52
                    elif i >= 18:
                        hi = 11.37 if i == 18 else 11.17
                    span(hi, END + 0.22, broken_start=True)
            elif i in (8, 9, 10, 11, 12, 13, 14, 15, 16, 19, 20):
                span(4.02, 6.94)
                span(6.94, rng.uniform(8.33, 9.48), broken_end=True)
                span(rng.uniform(11.13, 11.86), END + 0.22, broken_start=True)
            else:
                span(4.02, 6.94)
                span(6.94, 9.60)
                span(9.60, END + 0.22)

    # Remains of the battens above the sanctuary. The uneven spaces
    # produce separate bands of daylight over the rose and the left lancet.
    for u, start, end in [
        (1.84, 9.2, 12.76),
        (2.07, 8.85, 12.8),
        (2.49, 9.43, 12.83),
        (2.80, 9.06, 12.9),
        (3.04, 8.92, 12.8),
    ]:
        beam((u, height(u) + 0.141, start), (u + 0.014, height(u + 0.014) + 0.141, end), 0.136, 0.061)
    # A skew plank catches under the purlin. Its loose end slides
    # towards the gable, leaving a clear shaft of sunlight beside it.
    beam((0.16, height(0.16) - 0.067, 6.35), (1.7, height(1.7) - 0.067, 7.95), 0.12, 0.063, PLANK)
    beam((0.16, height(0.16) - 0.067, 6.36), (0.34, 5.48, 6.19), 0.055, 0.046, LEAD)
    beam((1.66, height(1.66) - 0.053, 8.19), (2.07, 4.30, 8.95), 0.078, 0.093)
    beam((1.66, height(1.66) - 0.053, 8.19), (1.65, 4.39, 8.66), 0.071, 0.051, LEAD)

    # A pair of queen posts supports the last roof bay. The tie
    # interrupts the bands of sunlight just above the left lancet.
    d = 11.79
    beam((-POST, 4.31, d), (POST, 4.31, d), 0.125, 0.158)
    for side in (-1, 1):
        x = side * POST
        beam((x, 3.85, d), (x, 4.32, d), 0.164, 0.151)
        beam((x, 3.90, d), (x - side * 0.59, 4.30, d), 0.092, 0.093)
        # Cap the uprights with a short plate under the surviving rafters.
        u = 0.92 * side
        beam((u, 4.32, d), (u, height(u) - 0.073, d), 0.158, 0.121)
        beam((u, height(u) - 0.087, 11.43), (u, height(u) - 0.087, 12.19), 0.146, 0.16)

    # The cable rests flat on the tie. Flare the shoulders over the
    # two arrises and let the kink pull the lower loop out of true.
    def cable(t):
        s, c = sin(t), cos(t)
        x = 0.64 + 0.281 * c - 0.086 * s + 0.029 * cos(2 * t)
        if s > 0:
            return x, min(4.125, 3.66 + 0.548 * s), 6.94 + 0.214 * c * (1 + 0.45 * s**2)
        return x, 3.66 + 0.505 * s, 6.94 + 0.214 * c

    for j in range(24):
        beam(cable(j * pi / 12), cable((j + 1) * pi / 12), 0.019, 0.019, IRON)

    # The short, turned-back end of the broken wire still hangs
    # from the bottom of the stirrup.
    tail = [
        (0.095, 3.89, 6.85),
        (0.109, 3.42, 6.84),
        (0.098, 3.214, 6.87),
        (0.076, 3.163, 6.884),
        (0.043, 3.156, 6.88),
        (0.021, 3.195, 6.85),
    ]
    for a, b in zip(tail, tail[1:]):
        iron(a, b, 0.015, 0.015)

    # Low lean-to above the left gallery. Its rafters meet the wall plate.
    for i in range(29):
        d = -3.96 + 0.60 * i
        beam((-5.38, 3.79, d), (-WALL, 3.835, d), 0.118, 0.144)
    for i in range(10):
        x = -WALL - 0.084 - i * 0.168
        beam((x, 3.927, -4.09), (x, 3.927, END + 0.11), 0.168, 0.071, BOARDS)
