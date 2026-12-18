"""Hand-dipped votives for the two west shrines, in metres."""

from math import cos, sin, tau

from structure import at

CHAR = 'level/chapel/came'
WAX = 'level/chapel/wax'
HOT_WAX = 'level/chapel/wax_lit'
FLAME = 'level/chapel/flame'
TIP = 'level/chapel/flame_tip'


def circle(x, y, d, radius, sides):
    return [at(x + radius * cos(i * tau / sides), y, d + radius * sin(i * tau / sides)) for i in range(sides)]


def join(frame, material, lower, upper):
    # The edge of the melted lip and the curled flame are not planar.
    # Give each triangle its own tangent frame.
    for i, p in enumerate(lower):
        frame.face(material, (lower[i - 1], upper[i - 1], upper[i]), tile=0.15)
        frame.face(material, (lower[i - 1], upper[i], p), tile=0.15)


def wick(frame, x, d, y, angle, reach, flame_height):
    # A little blackened curl comes out of the molten pool. Leave its
    # tip exposed on spent candles and inside the flame on burning ones.
    dx, dz = cos(angle), sin(angle)
    end = y + reach
    a = at(x, y - 0.002, d)
    b = at(x, end - 0.0025, d)
    c = at(x + 0.0022 * dx, end, d + 0.0022 * dz)
    frame.beam(CHAR, a, b, 0.0022, tile=0.04)
    frame.beam(CHAR, b, c, 0.0016, tile=0.04)

    if flame_height is None:
        return

    # Start with a dark core that cups the charred wick. Above it the
    # luminous belly bends away into a thinner, orange tongue.
    def ring(t, width, lean):
        offset = lean * flame_height
        return circle(x + dx * offset, end + t * flame_height, d + dz * offset, width * flame_height, 10)

    last = ring(-0.045, 0.045, 0.045)
    frame.face(CHAR, last)
    for material, t, width, lean in [
        (CHAR, 0.026, 0.082, 0.038),
        (FLAME, 0.17, 0.135, 0.012),
        (FLAME, 0.36, 0.119, 0.024),
        (TIP, 0.69, 0.052, 0.091),
    ]:
        row = ring(t, width, lean)
        join(frame, material, last, row)
        last = row
    peak = at(x + dx * flame_height * 0.11, end + flame_height, d + dz * flame_height * 0.11)
    for i, p in enumerate(last):
        frame.face(TIP, (last[i - 1], peak, p))


def candle(frame, rng, x, d, base, height, lit):
    # Keep the draws per candle fixed so its neighbours stay put.
    radius = rng.uniform(0.012, 0.021)
    phase, slope = rng.random() * tau, rng.uniform(-0.04, 0.04)
    fall = rng.uniform(0.34, 0.96)
    width = rng.uniform(0.0017, 0.0031)
    lip = rng.uniform(0.0015, 0.0032)
    twist = rng.random() * tau
    wind = rng.random() * tau
    reach = rng.uniform(0.010, 0.014) if lit else rng.uniform(0.005, 0.011)
    flame_height = rng.uniform(0.032, 0.044) if lit else None
    top = base + height
    pool = top - 0.0075
    warm = HOT_WAX if lit else WAX

    def axis(y):
        lean = slope * (y - base)
        return x + lean * cos(phase), d + lean * sin(phase)

    def skin(angle, y, r):
        u, v = axis(y)
        return at(u + cos(angle) * r, y, v + sin(angle) * r)

    def thickness(a, y):
        # Successive dips leave a slightly thicker foot and uneven sides.
        t = (y - base) / height
        # Half-melted stubs have slumped towards the wick notch.
        bulge = 0 if lit else (1 - t) ** 2 * (0.17 + 0.13 * cos(a - phase))
        return radius * (1 + bulge - 0.095 * t + 0.029 * sin(3 * a + twist + t) + 0.037 * cos(2 * a + phase))

    def brim(a):
        # The lowest notch feeds the longest run down the side.
        notch = (0.5 + 0.5 * cos(a - phase)) ** 14
        return top + lip * (0.72 * sin(2 * a + twist) + 0.41 * sin(5 * a + wind) - 0.90 * notch)

    def spread(a):
        # A fresh tongue of wax flows out over the shorter, older lobes.
        lobe = (0.5 + 0.5 * cos(a - phase)) ** 6
        return (
            thickness(a, base)
            + 0.007
            + 0.002 * sin(3 * a + twist)
            + 0.001 * cos(7 * a + wind)
            + 0.016 * fall * lobe
        )

    angles = [phase + i * tau / 24 for i in range(24)]
    foot = [skin(a, base - 0.0008, spread(a)) for a in angles]
    # The puddle is concave. Use a central fan, not a fan from one edge.
    for i, p in enumerate(foot):
        frame.face(WAX, (at(x, base - 0.0008, d), foot[i - 1], p), tile=0.15)

    edge = [skin(a, base + 0.0015 + 0.0006 * cos(4 * a + twist), spread(a) - 0.001) for a in angles]
    heel = [skin(a, base + 0.004, thickness(a, base) + 0.0015) for a in angles]
    waist = [skin(a, base + height * 0.32, thickness(a, base + height * 0.32)) for a in angles]
    shoulder = [skin(a, brim(a) - 0.004, thickness(a, top)) for a in angles]
    rim = [skin(a, brim(a), thickness(a, top) * 0.91) for a in angles]
    inner = [skin(a, brim(a) - 0.0007, thickness(a, top) * 0.73) for a in angles]
    hollow = [skin(a, pool, radius * 0.47) for a in angles]
    last = foot
    for row in (edge, heel, waist, shoulder, rim):
        join(frame, WAX, last, row)
        last = row
    # Carry the warm reflection out of the molten pool just to the
    # crown of a burning taper. The spent lips stay cold and opaque.
    join(frame, warm, rim, inner)
    join(frame, warm, inner, hollow)
    frame.face(warm, hollow[::-1])
    u, v = axis(pool)
    wick(frame, u, v, pool, wind, reach, flame_height)

    # Fragments from trimming a spent wick lie half buried in the pool.
    if not lit and twist < 4.5:
        for a, distance in ((phase, 0.23), (wind, 0.34)):
            p = skin(a, pool, radius * distance)
            q = skin(a + 0.34, pool + 0.00025, radius * (distance + 0.03))
            frame.beam(CHAR, p, q, 0.00075, tile=0.04)

    # Narrow rivulets bend slightly as they cool, ending in rounded beads.
    runs = [(phase, fall, width * 1.34), (phase + 2.4 + sin(twist), 0.19 + 0.12 * cos(wind), width * 0.73)]
    if fall > 0.62:
        runs.append((phase + 4.65, 0.33 + 0.13 * sin(twist), width * 0.84))
    for angle, extent, size in runs:
        start = brim(angle) - 0.0017
        length = (start - base - 0.004) * extent
        bead = min(0.24, size / length)

        def drop(t, r, inset):
            y = start - t * length
            a = angle + 0.14 * (sin(t * 5 + twist) - sin(twist))
            distance = thickness(a, y) - size * inset
            u, v = axis(y)
            return circle(u + distance * cos(a), y, v + distance * sin(a), size * r, 8)

        last = drop(1, 0.45, 0.28)
        frame.face(WAX, last)
        for t, r, inset in [
            (1 - 0.48 * bead, 0.87, 0.10),
            (1 - bead, 1, 0.09),
            (1 - 2 * bead, 0.68, 0.20),
            (0.37, 0.66, 0.11),
            (0.09, 1, 0.28),
            (0, 0.50, 1.10),
        ]:
            row = drop(t, r, inset)
            join(frame, WAX, last, row)
            last = row
        frame.face(WAX, last[::-1])


def old_wax(frame, x, y, d, length, source):
    # A cold spill flows over the 12 mm bevel of the votive table.
    # Bury both skirts of the rivulet in the slab. The bead remains
    # attached to the vertical face above the recessed underside.
    # Narrow channels run from the old stubs into the broader spill
    # at the edge. The two paths cross different cracks in the stone.
    sx, sz = source
    last = None
    for dx, dy, dz, width, angle in [
        (sx, 0, sz, 0.005, 0),
        (sx, 0, sz + 0.014, 0.01, 0),
        (sx * 0.9, 0, sz + 0.029, 0.008, 0),
        (sx * 0.8, 0, -0.144, 0.006, 0),
        (sx * 0.58 - 0.009, 0, -0.123, 0.008, 0),
        (sx * 0.32 + 0.004, 0, -0.107, 0.011, 0),
        (0.008, 0, -0.081, 0.005, 0),
        (0.002, 0, -0.069, 0.019, 0),
        (0, 0, -0.048, 0.026, 0),
        (-0.003, 0, -0.027, 0.017, 0),
        (0, 0, -0.012, 0.013, 0.39),
        (0.001, -0.012, 0, 0.009, 1.18),
        (0, -0.023, 0, 0.006, tau / 4),
        (0.004, -length + 0.012, 0, 0.004, tau / 4),
        (0.004, -length + 0.006, 0, 0.007, tau / 4),
        (0.004, -length, 0, 0.002, tau / 4),
    ]:
        row = []
        width *= 0.5 + 7 * length
        for j in range(7):
            t = j * tau / 12
            h = min(0.005, width) * sin(t) - 0.001 if last and dy > -length else -0.001
            row.append(at(x + dx - width * cos(t), y + dy + h * cos(angle), d + dz + h * sin(angle)))
        if last:
            for i in range(6):
                frame.face(WAX, [last[i], row[i], row[i + 1]], tile=0.15)
                frame.face(WAX, [last[i], row[i + 1], last[i + 1]], tile=0.15)
        last = row
