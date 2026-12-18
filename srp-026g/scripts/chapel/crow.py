"""A perched hooded crow, with a folded wing and a three-forward, one-back grip."""

from math import cos, dist, sin, tau

from mesh import add, cross, mul, sub, unit
from structure import YAW

BLACK = 'level/chapel/plumage'
GREY = 'level/chapel/mantle'
HORN = 'level/chapel/came'


def crow(model, feet, yaw, head_turn, scale=1.0, *, pitch=0.0, slope=0.0):
    """Place the feet on a world-space ledge. Yaw and relative head turn
    are in radians, positive from +Z towards +X. Pitch looks down.
    Slope measures rise per metre across the nave. Profiles use mm.
    """
    s, c = sin(yaw), cos(yaw)
    sn, cs = sin(head_turn), cos(head_turn)
    sp, cp = sin(pitch), cos(pitch)

    def world(p):
        x, y, z = p
        return add(feet, mul((x * c + z * s, y, z * c - x * s), scale * 0.001))

    def turn(p):
        # The skull turns around the top of the neck.
        x, y, z = p
        y, z = y - 236, z - 76
        depth = z * cp + y * sp
        return x * cs + depth * sn, 236 + y * cp - z * sp, 76 + depth * cs - x * sn

    def skin(material, rings, vane=False):
        # Rings are anticlockwise when seen from the tip. Use the intact
        # inner barbs of the stock feather atlas, staying clear of its mask.
        count = len(rings[0])
        rings = [list(map(world, ring)) for ring in rings]

        def cap(points):
            # Keep even the small tips distinct at half-precision.
            size = max(dist(points[0], p) for p in points)
            model.face(material, points, tile=24 * size, offset=(0.513, 0.41))

        def uv(section, index):
            t = section / (len(rings) - 1)
            if vane:
                # The shaft of a flight feather curves through the atlas.
                x = 0.859 - 0.034 * t
                return x + (0.057 - 0.028 * t) * (1, 0, -1, 0)[index % count], 0.66 - 0.4 * t
            if material == HORN:
                return 0.36 + 0.04 * index / count, 0.4 + 0.071 * t
            if material == GREY:
                # The smaller breast feathers run from the spine
                # towards the belly, away from the long wing primaries.
                u = 1 - abs((section % 4) * 0.5 - 1)
                v = 1 - abs((index * 2 / count) - 1)
                return 0.486 + 0.069 * u, 0.20 + 0.28 * v
            # Keep the feather shaft along the flank. Mirror near the
            # edges of the feather instead of across the eye and cheek.
            turns = 4 if count % 4 == 0 else 2
            edge = round(count / (2 * turns))
            u = 1 - abs(((index + edge) * turns / count) % 2 - 1)
            return 0.486 + 0.069 * u, 0.20 + 0.28 * t

        def normal(j, i):
            # Centre the two tangents on the shared point, using a
            # one-sided difference at the first and last sections.
            across = sub(rings[j][(i + 1) % count], rings[j][i - 1])
            along = sub(rings[min(j + 1, len(rings) - 1)][i], rings[max(0, j - 1)][i])
            return unit(cross(across, along))

        cap(rings[0][::-1])
        for j in range(len(rings) - 1):
            a, b = rings[j : j + 2]
            for i in range(count):
                k = (i + 1) % count
                tex = [uv(j, i), uv(j, i + 1), uv(j + 1, i + 1), uv(j + 1, i)]
                if material == HORN:
                    # The toes curve tightly around the perch.
                    model.tiled_face(material, [a[i], a[k], b[k]], tex[:3])
                    model.tiled_face(material, [a[i], b[k], b[i]], [tex[0], tex[2], tex[3]])
                elif vane:
                    model.tiled_face(material, [a[i], a[k], b[k], b[i]], tex)
                else:
                    corners = [a[i], a[k], b[k], b[i]]
                    shade = [normal(j, i), normal(j, k), normal(j + 1, k), normal(j + 1, i)]
                    # At a sharp change in profile, leave room for the
                    # difference between the two triangles in this quad.
                    # Keep normals within roughly 23 degrees of each face.
                    side = sub(a[k], a[i])
                    length = sub(b[i], a[i])
                    flat = unit(cross(side, length))
                    diagonal = sub(b[k], a[i])
                    limit = 0.39 - max(
                        dist(flat, unit(cross(side, diagonal))),
                        dist(flat, unit(cross(diagonal, length))),
                    )
                    shade = [add(flat, mul(sub(n, flat), limit / max(limit, dist(n, flat)))) for n in shade]
                    # Across the breast, each triangle needs its own
                    # lengthwise tangent to follow the rounded outline.
                    if material == GREY:
                        model.face(material, corners[:3], uv=tex[:3], normals=shade[:3])
                        model.face(
                            material,
                            corners[:1] + corners[2:],
                            uv=tex[:1] + tex[2:],
                            normals=shade[:1] + shade[2:],
                        )
                    else:
                        model.face(material, corners, uv=tex, normals=shade)
        cap(rings[-1])

    def profile(material, rows, n, transform=lambda p: p):
        # Sections across the bird, running from tail to beak. Each row
        # gives depth, half-width, lower and upper contours and lateral offset.
        rings = []
        for z, w, low, high, x in rows:
            ring = []
            for i in range(n):
                a = tau * i / n
                ring.append(transform((x + w * cos(a), (low + high + (high - low) * sin(a)) / 2, z)))
            rings.append(ring)
        skin(material, rings)

    def feather(base, tip, width, normal, bow):
        # The two vanes meet along a raised shaft. Curve the distal half
        # back towards the body as it overlaps the next flight feather.
        axis = unit(sub(tip, base))
        across = unit(cross(normal, axis))
        up = cross(axis, across)
        rings = []
        for t, w in [(0, 0.49), (0.37, 1), (0.83, 0.68), (1, 0.12)]:
            mid = add(add(base, mul(sub(tip, base), t)), mul(up, 4 * bow * t * (1 - t)))
            rings.append(
                [
                    add(mid, mul(v, w * width * r))
                    for v, r in ((across, 1), (up, 0.28), (across, -1), (up, -0.16))
                ]
            )
        skin(BLACK, rings, vane=True)

    rise_x, rise_z = slope * cos(yaw - YAW), slope * sin(yaw - YAW)

    def grip(p):
        # The toes follow the rail. The angle eases out below the hock
        # so a sloping perch does not tilt the body or spread the legs.
        x, y, z = p
        rise = x * rise_x + z * rise_z
        return x, y + rise * min(1, max(0, (42 - y) / 28)), z

    def tendon(path):
        # Rotate each section through half the joint angle so that a
        # flexed toe remains a single solid all the way to its nail.
        rings = []
        for i, (p, r) in enumerate(path):
            direction = unit(sub(path[min(i + 1, len(path) - 1)][0], path[max(i - 1, 0)][0]))
            u = unit(cross(direction, (1, 0, 0)))
            v = cross(direction, u)
            rings.append(
                [add(p, add(mul(u, r * cos(tau * k / 5)), mul(v, r * sin(tau * k / 5)))) for k in range(5)]
            )
        skin(HORN, [list(map(grip, ring)) for ring in rings])

    # Full breast, grey saddle and narrow rump above the tail fan.
    profile(
        GREY,
        [
            (-145, 8, 84, 98, 0),
            (-128, 22, 82, 113, 0),
            (-104, 37, 77, 143, 0),
            (-63, 52, 68, 177, 0),
            (-24, 59, 65, 203, 0),
            (19, 58, 75, 222, 0),
            (54, 52, 93, 233, 0),
            (85, 38, 116, 227, 0),
            (106, 30, 133, 209, 0),
            (112, 12, 152, 188, 0),
        ],
        16,
    )
    for i in range(-4, 5):
        feather((i * 5, 97, -105), (i * 10, 19 + abs(i) * 2, -272 + i * i * 1.35), 11, (0, 1, 0), 3 + abs(i))

    # Black throat, ragged bib, and the turnable hood.
    def throat(p):
        # The collar sections follow the neck down into the breast.
        x, y, z = p
        return x, 203 + 0.8 * y - 0.6 * z, 83 + 0.6 * y + 0.8 * z

    profile(
        BLACK,
        [
            (-65, 11, -28, -5, 0),
            (-45, 28, -34, 24, 0),
            (-21, 39, -38, 40, 0),
            (0, 41, -38, 40, 0),
            (19, 35, -35, 32, 0),
            (32, 24, -23, 18, 0),
            (40, 8, -9, 6, 0),
        ],
        12,
        throat,
    )
    for i in range(-2, 3):
        feather(
            (i * 10, 192, 113 - abs(i) * 2), (i * 13, 135 + abs(i) * 6, 107 - abs(i) * 3), 10, (0, 0, 1), 2
        )
    profile(
        BLACK,
        [
            (26, 13, 221, 236, 0),
            (33, 21, 215, 250, 0),
            (43, 31, 209, 268, 0),
            (58, 38, 205, 278, 0),
            (76, 41, 204, 282, 0),
            (93, 39, 208, 280, 0),
            (106, 34, 214, 274, 0),
            (118, 27, 220, 263, 0),
            (126, 18, 229, 253, 0),
        ],
        16,
        turn,
    )
    # Convex culmen and a shorter lower mandible ending inside the hook.
    profile(
        HORN,
        [
            (109, 19, 234, 254, 0),
            (126, 16, 235, 253, 0),
            (150, 11, 234, 248, 0),
            (167, 6, 231, 240, 0),
            (181, 2, 225, 230, 0),
        ],
        10,
        turn,
    )
    profile(
        HORN,
        [(106, 18, 217, 235, 0), (126, 15, 222, 236, 0), (153, 10, 227, 235, 0), (177, 2, 228, 231, 0)],
        8,
        turn,
    )

    for side in (-1, 1):
        # Lateral eyes just under the brow and paired nares on the bill.
        profile(
            HORN,
            [
                (92, 3, 246, 254, 35 * side),
                (96, 6, 243, 257, 36 * side),
                (100, 7, 243, 257, 35 * side),
                (105, 5, 245, 255, 34 * side),
                (107, 2, 248, 252, 33 * side),
            ],
            8,
            turn,
        )
        # Pick out a tiny reflection in the upper lid with the same
        # pale, untextured material as the cold wax in this mesh.
        profile(
            'level/chapel/wax',
            [
                (95, 1, 252, 254, 41 * side),
                (97, 1.7, 251.3, 254.7, 41 * side),
                (99, 1, 252, 254, 41 * side),
            ],
            4,
            turn,
        )
        profile(
            BLACK,
            [(128, 1, 244, 246, 14 * side), (133, 2, 243, 247, 14 * side), (138, 1, 243, 245, 13 * side)],
            6,
            turn,
        )

        # The manus tapers rearward. Long outer primaries cross the rump,
        # with shorter secondaries overlapping their roots.
        x = side
        profile(
            BLACK,
            [
                (-156, 6, 76, 99, 36 * x),
                (-112, 14, 81, 133, 44 * x),
                (-65, 16, 96, 164, 53 * x),
                (-17, 19, 112, 194, 56 * x),
                (19, 18, 128, 203, 54 * x),
                (43, 12, 146, 202, 49 * x),
                (60, 8, 155, 194, 45 * x),
            ],
            10,
        )
        for i, length in enumerate((154, 160, 153, 138, 120, 97)):
            feather(
                ((59 + i * 1.6) * x, 107 + i * 9, -59),
                ((22 + 4 * i) * x, 50 + i * 7, -59 - length),
                10,
                (x, 0.32, 0),
                7,
            )
        # The shorter coverts overlap the secondaries down the shoulder.
        for i, depth in enumerate((-106, -99, -94, -83, -71)):
            feather(
                ((63 + i) * x, 140 + i * 11, 15),
                ((52 + i * 3) * x, 88 + i * 12, depth),
                12,
                (x, 0.4, 0),
                9,
            )
        for i, depth in enumerate((-43, -46, -34, -18)):
            feather(
                ((54 + i) * x, 154 + i * 11, 44),
                ((68 + i) * x, 117 + i * 15, depth),
                11,
                (x, 0.4, 0),
                12,
            )

        # Feathered thighs, backwards hock and scaled tarsus.
        profile(
            GREY,
            [
                (-42, 6, 52, 82, 27 * x),
                (-22, 16, 48, 100, 27 * x),
                (5, 18, 63, 111, 25 * x),
                (24, 9, 82, 98, 25 * x),
            ],
            8,
        )
        f = x * 28
        tendon([((f, 68, -28), 5), ((f, 50, -26), 5.5), ((f, 37, -17), 4), ((f, 10, 0), 4), ((f, 5, 4), 5)])
        for spread, reach in [(-14, 32), (1, 42), (12, 33), (-3, -29)]:

            def toe(t, y):
                return f + x * spread * t, y, 3 + t * reach

            tendon(
                [
                    (toe(0, 6), 3.7),
                    (toe(0.5, 3), 3.1),
                    (toe(0.85, 3.8), 3),
                    (toe(1, 2.6), 2.1),
                    (toe(1.09, 1.3), 1.2),
                    (toe(1.13, -1.4), 0.38),
                ]
            )
