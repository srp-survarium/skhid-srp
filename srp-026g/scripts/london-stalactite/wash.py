"""Receding water lines. A chalk skin by the radio and two stranded falls."""
from dataclasses import dataclass
from math import cos, dist, sin


def survey(vertices, faces):
    # Shared sand_base_s vertices in mm. Preserve the actual diagonals,
    # particularly the steep saddle either side of the south post.
    planes = []
    for face in faces:
        (x, y, z), (b, h, c), (d, k, f) = (vertices[i] for i in face)
        u, v = complex(b-x, c-z), complex(d-x, f-z)
        det = (u.conjugate()*v).imag
        planes.append((complex(x, z), v.conjugate()/det, u.conjugate()/det, y, h-y, k-y))

    def level(p):
        for start, v, u, base, dh, dk in planes:
            q = p*1000-start
            a, b = -(q*v).imag, (q*u).imag
            if min(a, b, 1-a-b) >= -.00001:
                return .001*(base+dh*a+dk*b)
        raise ValueError(f'Outside sand survey at {p}')

    return level


SHOULDER = survey((
    (9867, 2267, 12154), (11676, 3447, 13865), (11849, 2556, 11519),
    (10529, 1668, 10365), (16270, 2773, 8741), (14935, 2762, 9687),
    (16036, 3652, 11043), (13662, 2840, 10786), (13869, 2070, 8267),
    (14124, 1163, 5869), (12281, 765, 6400), (12634, 1219, 7360),
    (13703, 748, 4930), (12464, 2118, 9551), (11184, 1251, 8664),
    (11768, 607, 5528), (10346, 606, 6776), (10917, 778, 7710),
    (15282, 2167, 7325), (14908, 3748, 12240), (15975, 4723, 13521),
    (13551, 3712, 13233), (16532, 2107, 5987),
), (
    (0, 1, 2), (0, 2, 3), (4, 5, 6), (7, 5, 8), (9, 10, 11),
    (9, 12, 10), (7, 8, 13), (8, 9, 11), (11, 14, 13), (8, 11, 13),
    (15, 16, 10), (12, 15, 10), (10, 16, 17), (17, 14, 11), (10, 17, 11),
    (5, 4, 18), (18, 9, 8), (5, 18, 8), (5, 7, 19), (19, 20, 6),
    (5, 19, 6), (2, 7, 13), (13, 14, 3), (2, 13, 3), (19, 7, 21),
    (21, 7, 2), (1, 21, 2), (22, 9, 18),
))

BROW = survey((
    (12003, 1203, -19255), (10847, 1100, -19551), (10828, 870, -18495),
    (10155, 2892, -21837), (10054, 2045, -20802), (11054, 2280, -20542),
    (9893, 602, -17548), (9948, 854, -19068), (8913, 875, -18963),
    (9480, 2864, -21262), (10435, 3860, -23928), (8985, 3804, -24632),
    (8852, 602, -17876), (8915, 2670, -20929), (8440, 2175, -20529),
    (9283, 1937, -20530), (8102, 3069, -22330), (7866, 2437, -21203),
    (8611, 2847, -21429), (9063, 3183, -22333), (6779, 2752, -22799),
    (7835, 1636, -19929), (8904, 1429, -19731), (9822, 1303, -19789),
    (7675, 887, -18755), (7556, 602, -17498), (11851, 781, -18117),
    (10972, 571, -17264), (7829, 3566, -24571), (11338, 3189, -21631),
    (11674, 3890, -23698),
), (
    (0, 1, 2), (3, 4, 5), (6, 7, 8), (3, 9, 4), (3, 10, 11), (6, 8, 12),
    (13, 14, 15), (16, 17, 18), (3, 19, 9), (16, 20, 17), (19, 16, 18),
    (18, 13, 9), (19, 18, 9), (17, 21, 14), (14, 13, 18), (17, 14, 18),
    (14, 21, 22), (22, 23, 15), (14, 22, 15), (8, 21, 24), (24, 25, 12),
    (8, 24, 12), (26, 0, 2), (2, 6, 27), (26, 2, 27), (28, 16, 19),
    (19, 3, 11), (28, 19, 11), (9, 13, 15), (15, 23, 4), (9, 15, 4),
    (7, 23, 22), (22, 21, 8), (7, 22, 8), (4, 23, 1), (1, 0, 5),
    (4, 1, 5), (29, 3, 5), (1, 23, 7), (7, 6, 2), (1, 7, 2),
    (20, 16, 28), (10, 3, 29), (30, 10, 29),
))


def deck(p):
    return .5841-.0004*(p.real+12.75)


@dataclass(frozen=True)
class Scale:
    toe: complex      # World XZ, low point of the fresh break
    wing: complex     # Half span, looking uphill
    reach: float
    bow: float
    height: float
    cuts: int
    seed: float


# A few low plates detach from the post, skirt the radio case and
# disappear into the much older basin that crosses the cargo aisle.
CARGO = (
    Scale(-12.89+11.56j, .37+.10j, .408, .090, .060, 13, 1.53),
    Scale(-12.66+11.29j, .205+.23j, .318, .157, .044, 11, 4.77),
    Scale(-12.50+11.03j, .121-.096j, .212, .032, .027, 9, 3.19),
    Scale(-12.49+10.54j, .296-.185j, .394, .136, .037, 12, 2.44),
    Scale(-12.21+10.39j, .101-.126j, .126, .020, .023, 8, 6.24),
    Scale(-12.69+9.71j, .204-.28j, .472, .061, .031, 11, .33),
)

# Exposed upper edges of a dried basin. The cascade passed to the west
# of the pier, spreading out again below the narrow throat.
NORTH = (
    Scale(14.20+11.36j, .46-.058j, .235, .167, .063, 12, 3.26),
    Scale(13.71+11.12j, .264-.195j, .173, .061, .053, 10, 1.25),
    Scale(14.10+10.46j, .741-.25j, .407, .326, .142, 15, 5.38),
    Scale(13.55+9.36j, .53-.322j, .776, .402, .176, 17, .11),
    Scale(13.17+9.67j, .24+.049j, .291, .102, .084, 10, 4.78),
    Scale(13.57+8.78j, .468+.059j, .571, .087, .122, 12, 2.17),
    Scale(13.14+8.03j, .922-.411j, .635, .481, .182, 17, 3.84),
    Scale(13.76+7.82j, .394-.248j, .425, .182, .105, 12, 2.84),
    Scale(12.83+7.54j, .32-.051j, .323, .116, .068, 10, 1.25),
    Scale(12.62+6.78j, .52-.18j, .583, .170, .067, 13, 5.76),
)

# Water divided around the southern post. The left arm ends in a high
# fracture and only a few thin remnants survive on the right at foot level.
SOUTH = (
    Scale(8.81-22.44j, -.44+.075j, .265, .114, .077, 12, 3.28),
    Scale(9.46-22.36j, -.217-.145j, .186, .056, .054, 9, .84),
    Scale(9.46-21.75j, -.562-.104j, .448, .226, .151, 12, 1.22),
    Scale(8.53-21.42j, -.39+.249j, .526, .245, .167, 14, 5.35),
    Scale(8.39-20.96j, -.227+.039j, .365, .078, .097, 9, 2.47),
    Scale(9.85-20.97j, -.372-.224j, .578, .242, .139, 12, .68),
    Scale(10.21-20.39j, -.413-.152j, .476, .129, .111, 12, 2.98),
    Scale(9.91-19.43j, -.523-.094j, .518, .274, .106, 14, 5.45),
    Scale(9.67-19.01j, -.274+.137j, .391, .089, .061, 10, 2.18),
    Scale(9.89-18.49j, -.302-.043j, .259, .056, .043, 8, 4.71),
)


BEDS = {
    'wash_cargo': (-12.68+10.74j, deck, CARGO),
    'wash_shoulder': (13.48+9.06j, SHOULDER, NORTH),
    'wash_brow': (9.30-20.68j, BROW, SOUTH),
}


def groups():
    for name, (origin, bed, scales) in BEDS.items():
        yield name, origin.real, origin.imag, [(origin, bed, scale) for scale in scales]


def cut(bed, scale, t, lod):
    a = scale.seed
    up = 1j*scale.wing/abs(scale.wing)
    turn = t*t*(1+.34*t*sin(a)) + .07*sin(8*t+a)
    wave = .046*sin(17*t+a) + .032*cos(9*t-2*a)
    p = scale.toe + t*scale.wing + up*(turn*scale.bow + wave*scale.reach)

    # Break one side of the rim. On narrow scales the notch cuts so
    # far back that a smaller chip survives on the far side of the gap.
    notch = max(0., 1.-abs(t-.39*cos(a))*3.9)**2
    shoulder = min(1., (1.-abs(t))*3.85)
    depth = scale.reach*(.28+.67*(1.-t*t)+.092*sin(8*t+2*a)-.24*notch)
    y = bed(p)
    rise = scale.height
    if bed is BROW:
        # Keep the worn crossing under the suspended curtain nearly bare.
        distance = abs(p-(9.47-20.16j))
        rise = min(rise, .018+max(0., distance-.53)*.19)
    lip = max(.26*rise, min(1.05*rise, rise+bed(scale.toe)-y))
    lip *= (1.-.85*notch)*(.953+.047*sin(12*t+a))
    sill = .34+.12*cos(5*t-a)
    back = .59+.12*sin(7*t+2*a)
    # A thin turned edge, a shallow tread, then a scoured return. Bury
    # all four edges even where the bank rolls away under the coarser mesh.
    bury = .024 if bed is deck else (.085 if not lod else .15)
    profile = ((-.19, -bury), (-.069, .25*lip), (0., lip), (.072, .965*lip),
               (sill, .48*lip), (back, (.54-.32*notch)*lip), (1., -bury))
    for j in ((0, 2, 5, 6) if lod else range(7)):
        distance, h = profile[j]
        q = p+up*(distance*depth)
        base = bed(q)
        if 2 < j < 6:
            # Almost level water lip. Above it the scallop climbs with
            # the sand rather than slicing through a change in grade.
            h = max(.26*h, min(1.06*lip, h+y-base))
        yield q, base+shoulder*h-(1.-shoulder)*bury


def grow(surface, shape, lod):
    origin, bed, scale = shape
    n = (scale.cuts+1)//2 if lod else scale.cuts
    rows = []
    rim = 1 if lod else 2
    v = .17*cos(scale.seed)
    previous = None
    for i in range(n+1):
        section = cut(bed, scale, 2*i/n-1., lod)
        points = [(p.real-origin.real, h, p.imag-origin.imag) for p, h in section]
        # Measure both UV axes in metres, following the crest so that
        # recession of the back edge cannot distort the visible face.
        if previous is not None:
            v += dist(previous, points[rim])/.69
        previous = points[rim]
        arc = [0.]
        for p, q in zip(points, points[1:]):
            arc.append(arc[-1]+dist(p, q))
        u = .27*sin(scale.seed)
        rows.append([(p, (u+(s-arc[rim])/.69, v)) for p, s in zip(points, arc, strict=True)])
    surface.sheet(rows)


def check_position(group, x, y, z):
    origin, bed, _ = BEDS[group.name]
    p = complex(x, z)
    assert abs(p) < (2. if bed is deck else 3.7)
    assert -.152 < y-bed(origin+p) < (.07 if bed is deck else .21)
