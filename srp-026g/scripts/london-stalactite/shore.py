"""Flowstone below the northern duct, from the sand crest to the older gours.

The upper bank has been almost entirely petrified. Between the lobes are
three dark baths, each fed by a different point on the old metalwork. The
middle spillway breaks to the west and ends in the older rim_north pool.
"""
from dataclasses import dataclass
from math import cos, dist, sin
from random import Random

from lamina import seam


ORIGIN = -4.85+20.13j

# Millimetres, world XYZ. These are the shared vertices and triangle
# diagonals of terrain_all/sand_base_s here. The ridges between the
# caught drips change slope quite sharply, even within a single cup.
BANK = (
    (-8943, 1546, 18910), (-8028, 1215, 18185), (-9257, 948, 17860),
    (-10990, 3302, 22039), (-9344, 4723, 24587), (-8323, 3521, 22137),
    (-9901, 2055, 19883), (-8127, 2464, 20288), (-7392, 2039, 19238),
    (-7133, 1195, 17907), (-4589, 3587, 22309), (-6417, 4723, 24407),
    (-4057, 4723, 23573), (-2495, 3724, 21539), (-3154, 2426, 20002),
    (-713, 2363, 17979), (-541, 3528, 20433), (-2267, 1918, 17725),
    (-3149, 1954, 18006), (-3588, 2094, 18670), (-4234, 2002, 18504),
    (-4304, 1766, 17641), (-4884, 1586, 17106), (-4441, 1434, 16985),
    (-3963, 1553, 17291), (-3843, 1847, 17769), (-3549, 1699, 17279),
    (-2737, 1235, 16290), (-3327, 1357, 16401), (-349, 1501, 15899),
    (-1825, 1154, 15851), (-6311, 2081, 19054), (-6204, 1132, 17584),
    (-6624, 2902, 20346), (-6396, 3628, 22201), (-5066, 2696, 20477),
    (-4892, 1955, 18840), (-5390, 1229, 17350), (1264, 1909, 15812),
    (1501, 3280, 18234), (1781, 4723, 20870), (-4, 4723, 21804),
    (-2005, 4723, 22550), (-6892, 712, 16843), (-5478, 718, 16339),
    (-7922, 673, 17310),
)
FACES = (
    (0, 1, 2), (3, 4, 5), (6, 3, 5), (7, 6, 5), (6, 7, 0), (7, 8, 0),
    (8, 1, 0), (9, 1, 8), (10, 11, 12), (13, 14, 10), (15, 14, 16), (17, 14, 15),
    (18, 14, 17), (19, 14, 18), (14, 19, 20), (14, 13, 16), (19, 21, 20), (21, 22, 20),
    (23, 22, 21), (23, 21, 24), (21, 25, 24), (19, 25, 21), (26, 19, 18), (26, 25, 19),
    (27, 18, 17), (27, 28, 18), (28, 26, 18), (17, 15, 29), (30, 27, 17), (30, 17, 29),
    (9, 8, 31), (32, 9, 31), (7, 33, 8), (8, 33, 31), (34, 7, 5), (34, 33, 7),
    (4, 11, 5), (11, 34, 5), (35, 34, 10), (34, 11, 10), (35, 33, 34), (31, 33, 35),
    (36, 31, 35), (36, 32, 31), (32, 36, 37), (36, 20, 37), (20, 22, 37), (36, 14, 20),
    (14, 36, 35), (14, 35, 10), (13, 10, 12), (24, 25, 26), (15, 38, 29), (38, 15, 39),
    (16, 40, 39), (41, 40, 16), (15, 16, 39), (13, 41, 16), (13, 42, 41), (42, 13, 12),
    (9, 32, 43), (43, 32, 44), (32, 37, 44), (1, 45, 2), (45, 1, 9), (45, 9, 43),
)


def slopes():
    for face in FACES:
        (x, y, z), (b, h, c), (d, k, f) = (BANK[i] for i in face)
        u, v = complex(b-x, c-z), complex(d-x, f-z)
        signed = u.real*v.imag-u.imag*v.real
        yield complex(x, z), v/signed, u/signed, y, h-y, k-y


PLANES = tuple(slopes())


def altitude(p):
    for origin, v, u, base, dh, dk in PLANES:
        q = p*1000 - origin
        a = q.real*v.imag - q.imag*v.real
        if a < -.00001:
            continue
        b = q.imag*u.real - q.real*u.imag
        if b >= -.00001 and a+b <= 1.00001:
            return .001*(base+a*dh+b*dk)
    raise ValueError(f'north bank survey ends before {p}')


def put(surface, sections, seed):
    """Measure both texture axes in metres along the folded stone."""
    rows = []
    s = .17*cos(seed)
    prev = None
    for section in sections:
        xyz = [(p.real-ORIGIN.real, y, p.imag-ORIGIN.imag) for p, y in section]
        mid = xyz[len(xyz)//2]
        if prev is not None:
            s += dist(mid, prev)/.76
        prev = mid
        row = []
        u = .23*sin(seed)
        for i, q in enumerate(xyz):
            if i:
                u += dist(q, xyz[i-1])/.76
            row.append((q, (u, s)))
        rows.append(row)
    surface.sheet(rows)


@dataclass(frozen=True)
class Bath:
    toe: complex      # lowest point of the crest, seen from downstream
    wing: complex     # half span in the plane of the deck
    bow: float        # bend around the notch
    reach: float      # distance back to the sand
    rise: float
    seed: float

    def steps(self, lod):
        n = round(12 + abs(self.wing)*25 + 6*self.bow)
        # The chalk cap and its sill must retain the very same rim.
        near = round(.82*n) if self.rise < .23 else n
        return (near, max(10, n//2), max(6, n//4))[lod]

    def section(self, t):
        u = 2*t-1
        a = self.seed
        up = 1j*self.wing/abs(self.wing)
        # One shoulder grows over the next cell. On the other side the
        # low point of a breached crest migrates with successive floods.
        shoulder = u*u*(1+.31*u*sin(a))
        slope = .12*sin(8*t+a) + .075*cos(18*t-1.6*a)
        corrugation = .043*sin(35*t+3*a) + .018*sin(79*t+a)
        p = self.toe + self.wing*u + up*(self.bow*shoulder+self.reach*(slope+corrugation))
        y = altitude(p)
        edge = min(1., (1.-abs(u))*4.2)
        notch = max(0., 1.-abs(u-.48*cos(a))*4.7)**2
        head = min(1.19*self.rise, max(.23*self.rise, altitude(self.toe)+self.rise-y))
        head *= 1.-.39*notch + .04*sin(7*t+a) + .029*cos(39*t-2*a)
        crown = y-.058+edge*(.058+head)
        breadth = self.reach*(.23+.72*(1.-u*u)+.11*cos(16*t+a))
        gauge = min(.039, .18*self.rise)*(.76+.23*sin(15*t+a)+.21*cos(39*t+a))
        # Pinch the white edge down into the stone at either end.
        return p, up, crown, breadth, min(.205*breadth, gauge*(.14+.86*edge))


# Perched under the rail, then following the old sand divisions down to
# the stranded pool at (-7,17.4). Leave a continuous gap on the aisle side.
BATHS = (
    # Deepest basin, with a narrow dry return curling back up its east side.
    Bath(-5.14+20.26j, 1.12+.128j, .37, .644, .291, 1.78),
    Bath(-4.37+20.89j, .86-.095j, .24, .452, .225, 4.68),
    Bath(-4.02+20.01j, .47+.224j, .26, .295, .129, 2.12),
    # Upper and lower pools either side of the pinched throat.
    Bath(-2.93+20.22j, .992-.246j, .54, .56, .289, 5.51),
    Bath(-2.37+20.84j, .67-.391j, .17, .397, .241, 2.33),
    Bath(-3.41+19.48j, .95+.271j, .58, .62, .207, .19),
    Bath(-2.74+19.33j, .51-.18j, .32, .36, .141, 2.61),
    # The fractured western bowl sits directly below the second duct.
    Bath(-6.60+20.13j, .83-.197j, .37, .561, .284, 3.34),
    Bath(-7.35+20.64j, .55+.17j, .39, .361, .157, 5.68),
    Bath(-6.92+19.78j, .669-.249j, .42, .392, .176, .83),
    # Stepped overflow. Lower ridges are worn down to a crust underfoot.
    Bath(-5.88+19.71j, .945+.141j, .47, .489, .237, 1.10),
    Bath(-5.05+19.52j, .783-.213j, .22, .403, .161, 3.92),
    Bath(-5.47+19.13j, 1.06-.184j, .348, .394, .136, 5.14),
    Bath(-6.38+18.86j, .712+.032j, .341, .38, .092, 2.39),
    Bath(-5.98+18.37j, .54-.162j, .27, .293, .066, 4.81),
    Bath(-7.54+19.39j, .42+.13j, .30, .332, .119, 1.25),
    Bath(-4.29+19.01j, .509-.118j, .16, .306, .081, 4.13),
)


@dataclass(frozen=True)
class Sill:
    bath: Bath

    def section(self, t, lod):
        """Wet material, from the broken outer flange down to the pool bed."""
        p, up, h, depth, width = self.bath.section(t)
        down = p - up*(depth*.46+width)
        floor = altitude(down) - .064
        lip = h-.82*width
        # Submerged rise, undercut, a second rise. The low rib projects
        # outwards over the accumulated scum. Older layers are only exposed
        # where the main wall is high enough to shelter them.
        row = [(down, floor)]
        if lod < 2:
            row.append((p-.33*depth*up, floor+.52*(lip-floor)))
            if not lod and self.bath.rise > .14:
                row.append((p-.36*depth*up, floor+.60*(lip-floor)))
                row.append((p-.15*depth*up, floor+.69*(lip-floor)))
            row.append((p-.028*depth*up, floor+.87*(lip-floor)))
        row.append((p, lip))
        if not lod:
            row.append((p+1.1*width*up, h-1.36*width))
        # The dark bed climbs back through the sand. Keep a break in the
        # vertical profile at the waterline even on the distant mesh.
        row.append((p+.31*depth*up, h-.38*self.bath.rise))
        if not lod and self.bath.rise > .14:
            row.append((p+.68*depth*up, h-.40*self.bath.rise))
        tail = p + depth*up
        row.append((tail, altitude(tail)-.048))
        # Where the tide line meets a steep patch it can run back into
        # the bank. Bury its tail without carrying a hidden wall through
        # to any lower layer.
        return [(q, max(altitude(q)-.066, y)) for q, y in row]

    def grow(self, surface, lod):
        n = self.bath.steps(lod)
        put(surface, (self.section(i/n, lod) for i in range(n+1)), self.bath.seed)


@dataclass(frozen=True)
class Chalk:
    bath: Bath

    def section(self, t, lod):
        # Both feet of the lip are sunk into the darker material. The
        # down-slope one is the longest, where the mineral overhangs.
        p, up, h, _, w = self.bath.section(t)
        outer = (p-.69*w*up, h-.41*w)
        high = (p, h+.16*w)
        inner = (p+.86*w*up, h-.32*w)
        row = [(p+.04*w*up, h-2.67*w)]
        if lod != 2:
            row.append(outer)
        row.append(high)
        if lod != 2:
            row.append(inner)
        row.append((p+.65*w*up, h-1.98*w))
        return row

    def grow(self, surface, lod):
        n = self.bath.steps(lod)
        put(surface, (self.section(i/n, lod) for i in range(n+1)), self.bath.seed+1.376)


@dataclass(frozen=True)
class Flute:
    head: complex
    foot: complex
    width: float
    height: float
    seed: float

    def section(self, t, lod):
        along = self.foot-self.head
        right = 1j*along/abs(along)
        a = self.seed
        # Folds on the shallow rock widen below the break in grade. Their
        # upper ends disappear into the sand below the steel. On the broken
        # toe the two ridges wash out at slightly different distances.
        bend = .27*sin(a+8*t) + .13*cos(3*a-14*t)
        p = self.head + along*t + right*self.width*bend
        swell = .93 + .23*sin(1.63*a+11*t) + .085*sin(22*t-a)
        edge = min(1., 6*t, 5*(1.-t))
        fluting = .17*sin(2.4*a+5*t)
        profile = ((-1., 0.), (-.71, .61), (-.46, .74+fluting),
                   (-.28, .54), (.06, 1.), (.39, .87), (.74, .44), (1., 0.))
        if lod == 1:
            profile = (profile[0], profile[2], profile[4], profile[6], profile[7])
        elif lod == 2:
            profile = (profile[0], profile[4], profile[7])
        elif self.height < .175:
            profile = tuple(profile[i] for i in (0, 2, 3, 4, 5, 7))
        for u, h in profile:
            q = p+right*u*self.width*(.48+.65*t)*swell
            y = altitude(q)-.047 + edge*h*(self.height*swell+.047)
            yield q, y

    def grow(self, surface, lod):
        n = (9 if self.height < .175 else 11, 6, 4)[lod]
        put(surface, (list(self.section(i/n, lod)) for i in range(n+1)), self.seed)


def curtains():
    # Clusters rather than uniform ribs. The wide fans are interrupted
    # by two narrower dry clefts and a bend in the western slope.
    rng = Random('duct over the north bank')
    for head, foot, span, count, rise in (
            (-7.68+21.96j, -7.64+20.69j, .86, 6, .198),
            (-6.40+22.30j, -6.68+20.73j, 1.33, 8, .241),
            (-5.61+22.15j, -5.15+20.68j, .79, 5, .156),
            (-4.65+22.23j, -4.15+21.03j, 1.18, 7, .206),
            (-3.22+21.68j, -3.09+20.65j, .84, 5, .152),
            (-1.71+20.78j, -1.92+19.33j, 1.02, 6, .177),
            (-7.82+20.95j, -8.13+19.68j, .72, 4, .103),
            (-4.03+20.74j, -3.68+19.61j, .45, 3, .142)):
        step = span/count
        for i in range(count):
            u = (i-.5*(count-1)+rng.uniform(-.29, .29))*step
            start = head+u*.88+1j*rng.uniform(-.14, .09)
            end = foot+u*1.14+1j*rng.uniform(-.24, .26)
            yield Flute(start, end, step*rng.uniform(.72, 1.34),
                        rise*rng.uniform(.58, 1.22), rng.uniform(0., 6.28))


@dataclass(frozen=True)
class Cell:
    """Open honeycomb of small, spent pockets on the oldest waterlines."""
    centre: complex
    axis: complex
    ratio: float
    seed: float

    def section(self, t, lod):
        a = self.seed
        angle = 1.96 + .24*sin(a) + t*(5.33+.52*cos(2*a))
        edge = min(1., t*7, (1.-t)*6)
        tilt = 1.+.139*sin(3*angle+a)+.078*sin(7*angle-3*a)
        radius = self.axis*complex(cos(angle), self.ratio*sin(angle))*tilt
        height = abs(self.axis)*(.37+.14*sin(4*angle+2*a))
        section = ((1.24, 0.), (1.07, .72), (.99, 1.), (.90, .77), (.73, 0.))
        if lod:
            section = (section[0], section[2], section[4])
        for width, h in section:
            p = self.centre+radius*width
            yield p, altitude(p)-.032+edge*h*(height+.032)

    def grow(self, surface, lod):
        if lod == 2 or (lod and abs(self.axis) < .099):
            return
        n = 9 if lod else 12 if abs(self.axis) < .113 else 15
        put(surface, (list(self.section(i/n, lod)) for i in range(n+1)), self.seed)


def lace():
    # Each patch has a leading cell and a train of progressively smaller
    # basins, pinched at the margins. They break up the bare silt between
    # the long flutes without edging every pool in the same pattern.
    rng = Random('lace at the waterline')
    for centre, axis, count in (
            (-7.92+19.98j, .132+.031j, 5),
            (-7.34+19.11j, .14-.09j, 4),
            (-6.79+19.32j, .126-.03j, 5),
            (-5.04+18.74j, .16-.03j, 6),
            (-4.36+19.71j, .064+.117j, 4),
            (-3.56+19.05j, .168+.095j, 4),
            (-1.96+19.04j, .23-.10j, 4)):
        for i in range(count):
            ratio = rng.uniform(.53, .9)
            span = axis*(1-.64*i/count)*rng.uniform(.77, 1.14)
            yield Cell(centre, span, ratio, rng.uniform(.1, 6.2))
            centre += span*complex(1.47, rng.uniform(-.71, 1.01))


@dataclass(frozen=True)
class Vein:
    bath: Bath
    start: float
    stop: float
    thickness: float

    def grow(self, surface, lod):
        # Expose just a sliver of the cold layer at the fracture. Take
        # its endpoints directly from the crown at every subdivision.
        n = self.bath.steps(lod)
        first = max(1, round(n*self.start))
        last = min(n-1, max(first+2, round(n*self.stop)))
        trace = []
        for i in range(first, last+1):
            p, _, h, _, w = self.bath.section(i/n)
            trace.append((p-ORIGIN, h+.16*w))
        seam(surface, trace, self.thickness, self.bath.seed)


def groups():
    yield 'shore_fall', ORIGIN.real, ORIGIN.imag, [*map(Sill, BATHS), *curtains()]
    yield 'shore_lace', ORIGIN.real, ORIGIN.imag, [*map(Chalk, BATHS), *lace()]


def grow(surface, shape, lod):
    shape.grow(surface, lod)


def inclusions(name, x, z):
    if name == 'shore_lace':
        for i, start, end, width in (
                (0, .29, .66, .016), (3, .40, .71, .012),
                (7, .36, .75, .014), (10, .19, .45, .008), (13, .57, .81, .009)):
            yield Vein(BATHS[i], start, end, width)


def check_position(group, x, y, z):
    p = complex(group.x+x, group.z+z)
    assert -9.1 < p.real < .56 and 17.65 < p.imag < 22.95, (group.name, p)
    assert -.094 < y-altitude(p) < .47 and y < 4.16, (group.name, p, y)
