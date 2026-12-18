"""The broken columns over the three radiation centres, in metres.

Spar grows from both surfaces of the same fault. At the point where a
droplet should fall, the tube contracts to a thread and the water climbs
back up the other side. The middle stays open to walk and shoot through.
"""
from cmath import rect
from dataclasses import dataclass
from math import cos, sin, tau
from random import Random

from garage import world


@dataclass(frozen=True)
class Needle:
    root: complex
    height: float
    depth: float
    offset: complex
    bend: complex
    width: float
    seed: float

    def axis(self, t):
        return self.root + self.offset*t + self.bend*(4*t*(1-t))

    @property
    def shoulder(self):
        return .53 + .11*cos(self.seed)

    def grow(self, mesh, lod):
        # A long dark sheath, then exposed triangular plates. Split the
        # brightest layer into short sections at unequal intervals. The
        # smooth tangent across the fine thread gives way to wider facets
        # at the two beads of water near its point.
        if self.width < (.0, .020, .039)[lod]:
            return
        shoulder = self.shoulder
        bead = .795 + .074*sin(1.7*self.seed)
        # Distance down the growth, width, luminous tissue coordinate.
        profile = [(0., .86, .08), (.27, .61, .19),
                   (shoulder-.056, .39, .29), (shoulder, .52, .57),
                   (shoulder+.037, .18, .46), (bead-.018, .10, .33),
                   (bead, .22, .61), (bead+.018, .13, .52),
                   (.936, .107, .34), (.966, .325, .63),
                   (.988, .30, .74), (1., .045, .84)]
        if lod:
            profile = [profile[i] for i in ((0, 3, 5, 8, 9, 11) if lod == 1 else (0, 3, 8, 11))]
        elif self.width < .034:
            # Keep both bright knots and the exact joint of the fork.
            profile = [profile[i] for i in (0, 2, 3, 4, 6, 8, 9, 11)]
        rings = []
        sides = (7 if self.width >= .034 else 5, 4, 3)[lod]
        # The shoulder carries a fork. Keep its exact station on every
        # thread and spare the next loop only on almost straight straws.
        if lod == 1 and self.width < .034:
            sides = 3
            if abs(self.bend) < .052:
                del profile[2]
        sign = 1 if self.depth > 0 else -1
        for t, size, _ in profile:
            ring = []
            center = self.axis(t)
            width = self.width*size
            for i in range(sides):
                angle = sign*tau*i/sides
                point = center + rect(width, self.seed+.74*t)*complex(cos(angle), .62*sin(angle))
                ring.append((point.real, self.height - t*self.depth, point.imag))
            rings.append(ring)
        light = [(v,) for _, _, v in profile]
        mesh.rings(rings, light, self.seed, self.width, self.depth, wrap=self.seed/tau,
                   tip_normal=-sign if lod or self.width >= .034 else None)


def fissures(name, rng):
    """Return pairs of ends of a once continuous oblique column."""
    if name == 'elbow':
        # Two fraying edges on the underside of the western duct. Reach
        # deepest on the turn, where the flow had to change direction.
        for side in (-1, 1):
            for i in range(11):
                u = (i-5)*.11 + rng.uniform(-.041, .041)
                v = side*(.31 + .12*sin(u*6)) - .064
                root = complex(*world(u, v))
                tip = complex(*world(.68*u, v*.56 + .09*cos(6*u)))
                weight = (.5 + .5*cos(4.5*u - side))**2
                yield root, 4.137 if side == 1 else 4.742, tip, 3.13 - .43*weight, .17 + .13*weight
    elif name == 'crossing':
        # Nested, torn crescents. The stone grows radially inwards in
        # both directions, as if a single column had parted in tension.
        for start, span, count in ((-.23, 1.65, 12), (1.91, .79, 7), (3.4, 2.1, 14)):
            for i in range(count):
                t = (i + rng.uniform(.0, .67))/count
                a = start + span*t
                root = rect(.52 + .084*cos(5*a), a)
                tip = rect(.22 + .13*t, a+.56)
                weight = sin(t*3.14)**2
                yield root, 4.742, tip, 3.08 - .49*weight, .16 + .26*weight
    else:
        # The narrow cleft by the east pier is growing from the floor
        # faster than from the ceiling. Teeth form at two old waterlines.
        for row in (-1, 1):
            for i in range(9):
                u = row*(.34+.055*cos(2*i))
                v = (i-4)*.117
                root = complex(*world(u, v))
                tip = complex(*world(.57*u, .84*v - .05))
                weight = (1-abs(v))*(.91+.09*sin(i))
                yield root, 4.742, tip, 3.47 - .66*weight, .19 + .27*weight


# The upgrowth is rough, cleaved calcite. Restrict the wet layer to
# fractured edges and the inside of a few cups below the longest drops.
# Distance up the stem, relative width and position in the tissue map.
_BASE = ((0., .94, .09), (.24, .69, .12), (.53, .47, .19))
_SPIRE = _BASE + ((.69, .33, .28), (.78, .39, .43), (.81, .30, .51),
                  (.95, .11, .68), (1., .022, .76))
_CUP = _BASE + ((.75, .34, .24), (.87, .39, .31), (.96, .61, .49),
                (1., .68, .68), (1., .49, .72), (.91, .21, .53), (.89, .04, .20))
_FLAKE = ((0., .35, .11), (.49, .73, .21), (.72, .41, .33),
          (.91, .28, .43), (1., .029, .66))


@dataclass(frozen=True)
class Frost:
    root: complex
    height: float
    rise: float
    lean: complex
    bow: complex
    width: float
    bearing: float
    seed: float
    profile: tuple

    def axis(self, t):
        return self.root + self.lean*t + self.bow*(4*t*(1-t))

    def grow(self, mesh, lod):
        # The two knuckles at .24 and .53 carry the younger blades.
        # Neither moves on a coarser silhouette.
        profile = self.profile
        if profile == _FLAKE:
            if self.width < (0., .014, .022)[lod]:
                return
            sides = 3 if self.width < (.018, .026, .026)[lod] else 4
            if lod:
                profile = profile[::2]
            elif self.width < .023:
                profile = tuple(profile[i] for i in (0, 1, 2, 4))
        elif profile == _CUP:
            sides = (9, 7, 5)[lod]
            if lod:
                profile = tuple(profile[i] for i in (0, 1, 2, 4, 6, 7, 9))
        else:
            sides = (5 if self.width < .033 else 6, 5, 4)[lod]
            if lod:
                profile = tuple(profile[i] for i in (0, 1, 2, 4, 7))
            elif self.width < .033:
                profile = tuple(profile[i] for i in (0, 1, 2, 4, 5, 7))
        rings = []
        for t, size, _ in profile:
            ring = []
            # Curl the inner wall back down inside the tilted, chipped
            # lip. Keep the centre of the hollow over the mouth.
            u = 1. if self.profile == _CUP and t >= .89 else t
            p = self.axis(u)
            axis = rect(self.width*size, self.bearing+.39*u)
            for i in range(sides):
                a = -tau*i/sides
                rib = 1 + .21*cos(3*a+self.seed) + .11*sin(5*a+4*t)
                point = p + axis*rib*complex(cos(a), .61*sin(a))
                chip = .045*sin(a+self.seed) + .027*cos(3*a-self.seed)
                y = self.height + self.rise*(t+chip*size*t**4)
                ring.append((point.real, y, point.imag))
            rings.append(ring)
        light = [(v,) for _, _, v in profile]
        mesh.rings(rings, light, self.seed, self.width, self.rise, wrap=self.seed/tau,
                   tip_normal=1 if lod or self.width >= .033 or self.profile == _CUP else None,
                   balance_faces=True)


def frostwork(name, base, floor, tip, rise, width, seed):
    rng = Random(seed)
    vary = rng.uniform
    radial = base / abs(base)
    if name == 'crossing':
        # Whorls drawn into the eddy, on three broken arcs.
        fan = radial*1j
        width *= .93
        bow = radial*(.072+.019j)
        lean = .60*(tip-base) + fan*.062
        spread = .16
    elif name == 'pillar':
        # Two unequal organ-pipe ridges, split lengthwise by steep facets.
        fan = complex(*world(0, 1))
        bow = .034*radial
        lean = .36*(tip-base) + fan*vary(-.10, .061)
        spread = .094
    else:
        # A low frost feather catches on each side of the west elbow.
        fan = complex(*world(1, 0))
        bow = -.041*radial
        lean = .73*(tip-base) + fan*vary(-.083, .064)
        spread = .144
    crest = rise > {'crossing': .415, 'pillar': .405, 'elbow': .294}[name]
    height = min(.451, rise*(vary(.98, 1.10) if crest else vary(.49, 1.11)))
    angle = seed + .3*sin(seed)
    stalk = Frost(base, floor, height, lean, bow, width, angle, seed, _CUP if crest else _SPIRE)
    yield stalk
    # Short blades grow in opposing fans, sometimes extending past a
    # broken stump. Leave the tallest rims bare to catch the falling drops.
    for i in range(rng.randint(3, 7)):
        t = rng.choice((.24, .53))
        direction = fan*complex((-1)**i, vary(-.42, .42))
        up = height*(1-t)*vary(.29, .79 if crest else 1.03)
        reach = direction*spread*vary(.32, .94)
        yield Frost(stalk.axis(t), floor+height*t, up, reach+lean*.19, reach*.10,
                    width*vary(.176, .42), angle+.38*i, rng.random()*tau, _FLAKE)


def trail(bay):
    rng = Random('suspended/' + bay.name)
    vary = rng.uniform
    floor = (.586 if bay.name == 'elbow' else bay.floor) - .019
    for root, top, tip, end, rise in fissures(bay.name, rng):
        width = vary(.024, .065)
        bend = (tip-root)*complex(-.38, vary(-.17, .41))
        parent = Needle(root, top, top-end+vary(-.12, .05), tip-root, bend, width, rng.random()*tau)
        yield parent
        # Young translucent blades fork out of the tube at old breaks,
        # then start turning inwards again. Preserve the parent joint
        # at every sampling density, even when dropping its finer spines.
        # A fork must leave the same shoulder at each LOD. Attaching
        # along the smooth curve between rings can start it in empty air
        # once the parent is reduced to the low-poly outline.
        for _ in range(rng.randrange(2, 6)):
            age = vary(.36, .74)
            t = parent.shoulder
            edge = rect(vary(.033, .115), rng.random()*tau)
            length = parent.depth*(1-t)*vary(.39, 1.04)
            radius, seed = width*vary(.26, .55), rng.random()*tau
            if age > .575:
                yield Needle(parent.axis(t), top-parent.depth*t, length,
                             edge + .51*(tip-parent.axis(t)), -.30j*edge, radius, seed)
        if rise > .24:
            base = .79*root+.21*tip
            # Keep one seed per matching floor end. Refining the frost
            # must leave the ceiling fissures and their forks unchanged.
            yield from frostwork(bay.name, base, floor, tip, rise, width*1.24, rng.random()*tau)
