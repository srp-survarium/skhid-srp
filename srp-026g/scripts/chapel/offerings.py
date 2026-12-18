"""The Settlers' harvest wreath and the two crows on the west side."""

from math import cos, hypot, sin, tau
from random import Random

from crow import crow
from mesh import add, cross, mul, sub, unit
from structure import OAK, YAW, at, timber
from wood import grain

STRAW = 'level/chapel/straw'
RED = 'level/chapel/madder'
BARK = 'level/chapel/fruitwood'


def offerings(frame):
    # The upper rail carries a plaited ring of willow and straw. The
    # twists stand proud of the braces and are tied back to an iron peg.
    rng = Random(378)
    d = -3.787
    frame.beam('level/chapel/came', at(0.026, 2.696, -3.901), at(0.026, 2.724, -3.714), 0.036)

    def ring(a, r=0, depth=0):
        radius = 0.358 + 0.009 * sin(5 * a + 0.2) + 0.012 * cos(3 * a) + r
        return radius * cos(a), 2.332 + radius * sin(a) * 1.043, d + depth

    # Bend continuous withies into the hoop. Hide the long grain seam
    # behind each rod and leave the plait visible between the bindings.
    for j, material in enumerate((BARK, OAK, STRAW, OAK, BARK)):
        radius = 0.013 if material == STRAW else 0.017
        low, high, _ = grain(OAK, 3 * j + 1, 6 * radius)

        def stem(a):
            p = 7 * a + j * tau / 5
            return ring(a, 0.027 * cos(p), 0.025 * sin(p))

        def section(a):
            # Cut perpendicular to the actual curve so the texture stays
            # square where the stems loop under one another.
            along = unit(sub(stem(a + 0.001), stem(a - 0.001)))
            radial = unit(cross(along, (0, 0, 1)))
            lift = cross(radial, along)
            size = radius * (1 + 0.084 * sin(11 * a - j))
            row = []
            for k in range(6):
                t = (k - 1) * tau / 6
                r = add(mul(radial, size * cos(t)), mul(lift, size * sin(t)))
                row.append(at(*add(stem(a), r)))
            return row

        last = section(0)
        for i in range(56):
            row = section((i + 1) * tau / 56)
            u, end = i / 28, (i + 1) / 28
            for k in range(6):
                v = low + (high - low) * k / 6
                w = low + (high - low) * (k + 1) / 6
                frame.face(material, (last[k - 1], row[k - 1], row[k]), uv=[(u, v), (end, v), (end, w)])
                frame.face(material, (last[k - 1], row[k], last[k]), uv=[(u, v), (end, w), (u, w)])
            last = row

    # Taper the ears of the bound sheaves at both ends. Dry awns
    # stand above the tips of the grain.
    def ear(base, tip, width):
        x, y, d = base
        dx, dy, dz = (u - v for u, v in zip(tip, base))
        s = width / hypot(dx, dy)

        def kernel(t):
            u, v, w = x + t * dx, y + t * dy, d + t * dz
            return [
                at(u - dy * s, v + dx * s, w),
                at(u, v, w + width * 0.72),
                at(u + dy * s, v - dx * s, w),
                at(u, v, w - width * 0.72),
            ]

        lo, hi = kernel(0.26), kernel(0.59)
        for k in range(4):
            frame.face(STRAW, [at(*base), lo[k], lo[k - 1]], tile=0.16)
            frame.face(STRAW, [lo[k - 1], lo[k], hi[k], hi[k - 1]], tile=0.16)
            frame.face(STRAW, [hi[k - 1], hi[k], at(*tip)], tile=0.16)

    for i in range(11):
        a = i * tau / 11 - 1.8
        for j in range(5):
            base = ring(a, 0, 0.036)
            r = 0.011 + j * 0.017 + rng.uniform(-0.006, 0.009)
            angle = a + rng.uniform(0.18, 0.347)
            depth = rng.uniform(0.039, 0.058)
            tip = ring(angle, r, depth)
            end = ring(angle + 0.144, r + 0.046, depth + 0.005)
            timber(frame, rng, base, tip, 0.006, wood=STRAW)
            ear(tip, end, rng.uniform(0.007, 0.01))
            if j % 2:
                awn = ring(angle + 0.217, r + 0.063, depth + 0.011)
                timber(frame, rng, end, awn, 0.003, wood=STRAW)

        # Red cloth is pulled over the sheaf and back round the
        # willow. Give the taut band a fold that catches the side light.
        def binding(t):
            r = 0.051 * cos(t)
            z = 0.011 + 0.058 * sin(t)
            # Pull the bindings on a slight bias around each sheaf.
            # The raised fold narrows under tension at the front.
            lean = 0.015 * sin(t + i * 0.87)
            fold = 1.048 - 0.022 * sin(t)
            return [
                at(*ring(a + lean + step, r * m, z * m))
                for step, m in [(-0.037, 1), (-0.009, fold), (0.034, 1)]
            ]

        last = binding(0)
        for k in range(1, 17):
            row = binding(k * tau / 16)
            for j in (0, 1):
                frame.face(RED, [last[j], last[j + 1], row[j + 1], row[j]], tile=0.15)
            last = row

    # Frayed ribbons, folded lengthwise. Continue the crease all the
    # way down to the split tips. Both faces are visible from the aisle.
    # Leave a gap above both pull plates in the centre view.
    for i, length in enumerate((0.28, 0.426, 0.32, 0.474, 0.26), -2):
        x, y, z = ring(4.7 + 0.249 * i, 0.027, 0.038)
        cloth = RED if i % 2 else STRAW
        last = None
        for j in range(11):
            f = j / 10
            u = x + sin(7 * f + i) * 0.026 * f + 0.013 * i * f
            v = y - length * f
            w = z + 0.021 * f + sin(7 * f - i) * 0.028 * f
            angle = 0.97 * sin(i + 4 * f)
            width = 0.019 if i % 2 else 0.012
            row = [
                at(
                    u + width * k * cos(angle),
                    v + (fray if j == 10 else 0),
                    w + width * k * sin(angle) + (0.006 if k == 0 else 0),
                )
                for k, fray in ((-1, 0.006), (0, 0.014), (1, 0))
            ]
            if last:
                for k in (0, 1):
                    for face in [[last[k], row[k], row[k + 1]], [last[k], row[k + 1], last[k + 1]]]:
                        frame.face(cloth, face, tile=0.15)
                        frame.face(cloth, face[::-1], tile=0.15)
            last = row

    # Fit the claws to the slope of the barricade and the broken pew.
    crow(frame, at(0.594, 0.918, -3.637), YAW - 1.36, 0.88, pitch=0.25, slope=(0.81 - 0.93) / (1.12 + 1.06))
    crow(
        frame,
        at(1.775, 0.853, -2.965),
        YAW - 1.09,
        -0.36,
        1.08,
        pitch=-0.08,
        slope=(1.093 - 0.718) / (2.976 - 1.338),
    )
