"""Old seep on the high north bank. The dark glass survives between the leaks."""
from dataclasses import dataclass
from math import cos, sin, tau

from lamina import seam


# The first pair of hanger rods is the origin. Run along the steel carrier
# towards the second pair, 2.398 m away. Positive crossfall is uphill.
ORIGIN = -5.43125 + 20.4286j
ALONG = 2.232 - .879j
ALONG /= abs(ALONG)


def xyz(p, y):
    p *= ALONG
    return p.real, y, p.imag


# Vertical stations, from the buried head of a sheet to its turned edge.
# Retain the steps carrying the younger mineral and the optical seams.
SECTIONS = (
    ((0., 1.), (.118, 1.17), (.264, .86), (.352, .90),
     (.46, .63), (.705, .49), (.77, .31),
     (.842, .39), (.903, .255), (.955, .29), (1., .086)),
    ((0., 1.), (.118, 1.17), (.46, .63), (.705, .49),
     (.842, .39), (.955, .29), (1., .086)),
    ((0., 1.), (.46, .63), (.705, .49), (.955, .29), (1., .086)),
)


@dataclass(frozen=True)
class Pleat:
    # Each knot measures along and across the carrier, underside Y,
    # and half thickness at the old fracture. All four are in metres.
    knots: tuple
    roof: float
    phase: float

    def station(self, t, depth):
        i = min(int(t), len(self.knots)-2)
        f = t-i
        x, z, y, w = self.knots[i]
        a, b, h, r = self.knots[i+1]
        p = complex(x+f*(a-x), z+f*(b-z))
        s = f*f*(3.-2.*f)
        width = w+s*(r-w)
        u, v, _, _ = self.knots[0]
        du, dv, _, _ = self.knots[-1]
        along = complex(du-u, dv-v)
        facing = -1j*along/abs(along)
        # A long fold bends round the next. The finer mineral ridges
        # persist across successive waterlines as the lip thins.
        l = (p-complex(u, v))/along*abs(along)
        run = l.real
        k = self.phase + 26.*run + .74*sin(12.*run+self.phase) + .8*depth
        wave = .71*sin(k) + .26*sin(2.23*k+.9) + .12*cos(3.55*k+depth)
        curl = .68*sin(6.7*run+self.phase) + .24*cos(k+2.*depth)
        roll = wave*(.20+.39*depth) + curl*depth**3
        # At a drainage low the lowest edge hangs directly over its
        # surveyed drip point. Feather the curls into that wet channel.
        p += facing*width*roll*(1.-depth**6*(1.-4.*f*(1.-f)))
        chip = .013*sin(54.*run+self.phase)+.007*cos(91.*run-.9)
        foot = y+s*(h-y)+chip+.018*wave
        level = self.roof+depth*(foot-self.roof)
        return p, level, facing, width, run

    def cross_section(self, t, depth, gauge):
        p, level, face, width, run = self.station(t, depth)
        ridge = sin(13.*run+self.phase+5.*depth)
        grain = .091*cos(39.*run-1.9*depth+self.phase)+.062*sin(79.*run)
        thick = max(.003, width*gauge*(1.+grain))
        lip = thick*(.57+.29*ridge)*depth**2
        return (p+face*thick, level+lip), (p-face*thick, level+.33*lip)

    def samples(self, lod):
        if lod:
            n = 3 if lod == 1 else 1
            return [i/n for i in range((len(self.knots)-1)*n+1)]
        # Preserve every measured knot. The short runs near the straps
        # need fewer divisions along the steel than the long curtains.
        steps = [0.]
        for i, (a, b) in enumerate(zip(self.knots, self.knots[1:])):
            n = 4 if abs(complex(b[0]-a[0], b[1]-a[1])) < .23 else 5
            steps.extend(i+j/n for j in range(1, n+1))
        return steps

    def grow(self, mesh, lod):
        samples = self.samples(lod)
        rows = []
        for depth, gauge in SECTIONS[lod]:
            front, back = [], []
            # One mineral tile spans 48 cm along the old joint. Double
            # the density over the smallest scallops on the fittings.
            tile = .48 if self.roof > 4.7 else .27
            for t in samples:
                outer, inner = self.cross_section(t, depth, gauge)
                front.append(outer)
                back.append(inner)
            # Open out a transverse cut on the obscured side. Measure
            # the UVs along the actual ridges, including the end returns.
            line = [back[0], *front, *reversed(back)]
            row = []
            distance = self.phase*.13
            for j, (p, y) in enumerate(line):
                if j:
                    distance += abs(p-line[j-1][0])
                row.append((xyz(p, y), (distance/tile, (self.roof-y)/tile)))
            rows.append(row)
        start = len(mesh.points)
        mesh.sheet(rows)
        # Stitch each narrow lip across its thickness. A fan here would
        # cut obliquely through the rolled hollows between two lobes.
        stride = len(rows[0])
        end = start+(len(rows)-1)*stride
        for i in range(len(samples)-1):
            a, b = start+1+i, start+stride-1-i
            c, d = end+1+i, end+stride-1-i
            mesh.indices.extend((a, b, a+1, b, b-1, a+1,
                                 c, c+1, d, d, c+1, d-1))


# The two raised edges of the duct strap lie at -.715 and -.591, just
# below the 4.1213 m sheet metal. A hooked saddle straddles the strap
# and folds round the lower corner. The next strap shows through the gap.
SADDLE = Pleat((
    (-1.36, -.62, 4.088, .027), (-1.268, -.641, 4.038, .081),
    (-1.166, -.593, 3.925, .105), (-1.080, -.514, 3.874, .093),
    (-.982, -.498, 3.95, .093), (-.868, -.553, 3.947, .056),
    (-.714, -.637, 4.034, .078), (-.585, -.654, 4.061, .041),
    (-.501, -.648, 4.093, .015)), 4.156, .64)

RETURN = Pleat((
    (-1.31, .196, 4.073, .027), (-1.342, .056, 4.014, .069),
    (-1.323, -.149, 3.956, .058), (-1.355, -.318, 4.024, .077),
    (-1.338, -.456, 3.986, .055), (-1.296, -.573, 3.919, .068),
    (-1.21, -.711, 4.036, .037)), 4.163, 3.1)

LAP = Pleat((
    (-1.208, -.662, 4.051, .022), (-1.092, -.641, 3.968, .056),
    (-1.016, -.619, 3.907, .047), (-.902, -.641, 4.026, .054),
    (-.767, -.714, 4.048, .037), (-.663, -.706, 4.082, .013)), 4.136, 5.84)

# Another, drier fold comes down the outside of the trunking. Keep the
# strip below the inspection joint and the centre of the duct exposed.
GUTTER = Pleat((
    (-.707, 1.372, 4.064, .032), (-.553, 1.239, 4.017, .081),
    (-.456, 1.054, 3.986, .096), (-.41, .83, 4.044, .066),
    (-.38, .615, 3.975, .086), (-.418, .495, 3.962, .077),
    (-.428, .277, 4.019, .096), (-.396, .166, 4.069, .019)), 4.19, 1.68)

# The short end of the steel channel starts at -.154. The first pair of
# hanger wires rises from its upper lip to the concrete at Y4.726.
SOCKET = Pleat((
    (-.26, .062, 4.647, .023), (-.168, .053, 4.536, .066),
    (-.094, .026, 4.417, .073), (.007, .005, 4.331, .084),
    (.081, -.018, 4.387, .076), (.19, -.034, 4.568, .059),
    (.285, -.046, 4.677, .023)), 4.747, 4.74)

# Retain the dark face of the lamp from .284 to 1.784. Only the end cap
# and a short stretch of its back rim carry the younger, hanging crust.
CUFF = Pleat((
    (-.139, .009, 4.301, .024), (-.025, -.012, 4.205, .054),
    (.118, .031, 4.151, .082), (.227, .101, 4.023, .094),
    (.322, .179, 3.994, .067), (.417, .16, 4.094, .068),
    (.566, .113, 4.209, .047), (.689, .09, 4.285, .019)), 4.362, 2.06)

# Branch of the same slab joint that has not yet reached the metal.
# Only narrow, intermittent white ribs show between the two deep wet cuts.
TRACE = Pleat((
    (.139, -.018, 4.654, .016), (.355, .104, 4.6, .051),
    (.664, .135, 4.676, .042), (.862, .292, 4.617, .064),
    (1.049, .288, 4.661, .042), (1.304, .491, 4.566, .083),
    (1.528, .458, 4.472, .056), (1.763, .633, 4.51, .084),
    (1.989, .706, 4.636, .029)), 4.747, 6.37)

BONNET = Pleat((
    (1.477, .802, 4.608, .032), (1.677, .742, 4.403, .131),
    (1.815, .737, 4.16, .126), (1.942, .804, 4.249, .137),
    (2.072, .899, 4.127, .181), (2.186, .888, 4.049, .124),
    (2.2974, .91055, 3.992, .105), (2.419, .916, 4.082, .146),
    (2.585, .868, 4.279, .118), (2.81, .759, 4.19, .121),
    (2.987, .658, 4.408, .118), (3.281, .58, 4.638, .041)), 4.748, .92)

CREASE = Pleat((
    (1.647, .613, 4.589, .043), (1.819, .64, 4.321, .098),
    (1.96, .639, 4.217, .118), (2.074, .651, 4.265, .111),
    (2.199, .769, 4.115, .085), (2.327, .782, 4.2, .073),
    (2.451, .684, 4.369, .084), (2.521, .573, 4.559, .041)), 4.743, 3.86)

# This leak followed the next wire down onto the upper flange. Its two
# narrow tails stop short of the second lens and the lower aisle.
BRIDGE = Pleat((
    (2.185, .724, 4.558, .047), (2.249, .549, 4.397, .126),
    (2.288, .402, 4.442, .097), (2.319, .269, 4.269, .091),
    (2.395, .126, 4.31, .102), (2.393, .004, 4.359, .078),
    (2.462, -.091, 4.536, .057), (2.536, -.226, 4.673, .032)), 4.746, 1.27)

PLEATS = (SADDLE, RETURN, LAP, GUTTER, SOCKET, CUFF, TRACE, BONNET, CREASE, BRIDGE)


@dataclass(frozen=True)
class Tube:
    parent: Pleat
    knot: int
    bottom: float
    bore: float

    def grow(self, mesh, lod):
        if self.bore < (0., .007, .010)[lod]:
            return
        x, z, _, _ = self.parent.knots[self.knot]
        # Make the root continuous with a station retained at every LOD.
        start, top, _, mass, _ = self.parent.station(self.knot, .705)
        drop = top-self.bottom
        seed = self.knot*1.93+self.parent.phase
        width = min(.51*mass, 4.3*self.bore)
        neck = min(.61, .083/drop)
        # Return the lip into its own bore. The shadow inside a soda
        # straw stays visible under the thin ring of reflected light.
        rim = ((0., width), (.18*neck, width*.91), (.51*neck, width*.57),
               (neck, self.bore*1.26), (.79, self.bore), (.948, self.bore*.96),
               (1., self.bore*1.19), (.998, self.bore*.66), (.927, self.bore*.53))
        if lod:
            rim = (rim[0], rim[2], rim[3], rim[6])
        n = (9, 6, 4)[lod]
        rings = []
        for t, r in rim:
            ring = []
            centre = start+(complex(x, z)-start)*min(1., t/neck)
            for i in range(n):
                a = seed+tau*i/n
                scale = 1.+(.136 if t < neck else .041)*sin(3*a+5*t+seed)
                p = centre + r*scale*complex(cos(a), sin(a))
                ring.append(xyz(p, top-drop*t))
            rings.append(ring)
        mesh.rings(rings, rim, seed, width, drop, tip_normal=-1,
                   profile_uv=mesh.stone_uv(rings, seed, .52))


# The three long, wet bores discharge over the successive basins on
# the sand. The others are dry and terminate up in the folded edges.
TUBES = (Tube(SADDLE, 3, 3.772, .011), Tube(CUFF, 4, 3.887, .012),
         Tube(BONNET, 6, 3.862, .013), Tube(BONNET, 5, 3.953, .0054),
         Tube(BONNET, 7, 3.972, .0072), Tube(BONNET, 9, 4.087, .006),
         Tube(CREASE, 4, 4.014, .0083), Tube(RETURN, 2, 3.899, .0053),
         Tube(LAP, 2, 3.826, .0068), Tube(GUTTER, 5, 3.858, .0075),
         Tube(CUFF, 3, 3.951, .006), Tube(SOCKET, 2, 4.269, .0057))


@dataclass(frozen=True)
class Curl:
    parent: Pleat
    knot: int
    path: tuple

    def grow(self, mesh, lod):
        if lod == 2:
            return
        # Small eccentric crystals grow out of the side of an older
        # flute. Successive sections turn sideways, then curl upwards.
        root, level, out, _, _ = self.parent.station(self.knot, .705)
        n = 7 if not lod else 4
        rings, profile = [], []
        for side, reach, rise, width in self.path:
            ring = []
            centre = root+out*complex(reach, side)
            for j in range(n):
                a = tau*j/n
                p = centre+1j*out*width*cos(a)
                ring.append(xyz(p, level+rise-width*sin(a)))
            rings.append(ring)
            profile.append((reach/self.path[-1][1], width))
        mesh.rings(rings, profile, self.parent.phase, .024, self.path[-1][1])


CURLS = (
    Curl(SADDLE, 2, ((0., 0., 0., .031), (.009, .049, -.018, .022),
                     (.025, .085, -.037, .014), (.036, .106, -.046, .012),
                     (.051, .129, -.044, .008), (.071, .143, -.038, .009),
                     (.076, .152, -.019, .004))),
    Curl(SADDLE, 2, ((0., 0., 0., .022), (.009, .049, -.018, .018),
                     (.025, .085, -.037, .011), (.011, .099, -.059, .008),
                     (.002, .114, -.075, .006), (.008, .124, -.078, .003))),
    Curl(BONNET, 8, ((0., 0., 0., .039), (.023, .086, -.018, .027),
                     (.039, .124, -.061, .019), (.027, .154, -.068, .011),
                     (.011, .175, -.048, .014), (-.01, .193, -.039, .008),
                     (-.029, .204, -.02, .006), (-.032, .211, -.003, .002))),
)


@dataclass(frozen=True)
class Inlay:
    parent: Pleat
    start: int
    end: int
    radius: float

    def grow(self, mesh, lod):
        # Bind the inlay to the actual edge vertices so even the sparse
        # distant hem retains the same breaks between the exposed bands.
        trace = []
        for t in self.parent.samples(lod):
            if self.start <= t <= self.end:
                outer, _ = self.parent.cross_section(t, .955, .29)
                p, y = outer
                trace.append((p*ALONG, y))
        seam(mesh, trace, self.radius, self.parent.phase)


def groups():
    yield 'rail_north', ORIGIN.real, ORIGIN.imag, [*PLEATS, *TUBES, *CURLS]


def grow(surface, shape, lod):
    shape.grow(surface, lod)


def inclusions(name, x, z):
    yield Inlay(SADDLE, 2, 4, .010)
    yield Inlay(RETURN, 4, 5, .006)
    yield Inlay(CUFF, 3, 5, .008)
    yield Inlay(BONNET, 4, 6, .013)
    yield Inlay(BONNET, 8, 9, .009)
    yield Inlay(CREASE, 2, 3, .007)


def check_position(group, x, y, z):
    p = complex(x, z)/ALONG
    assert -1.65 < p.real < 3.52 and -.95 < p.imag < 1.58
    assert 3.68 < y < 4.76
    # No low pendants over the edge of the traversable slope.
    if p.real > .80 and p.imag < .31:
        assert y > 4.16
