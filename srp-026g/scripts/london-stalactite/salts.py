"""Lime above the high sand. The lowest damp strap still glistens."""
from dataclasses import dataclass
from math import cos, dist, sin, tau
from random import Random

from garage import DUCT, SLAB, world
from thresholds import Deposit


# The hairlines break at a dry gap or pick up again on a different
# substrate. Each drop site is a knot on the fracture, with the reach
# of the longest surviving straw and the number of short ones beside it.
# Coordinates follow the original ventilation grid.
_TRACKS = {
    'south': (
        (4.257, ((11.43, -17.48), (11.41, -17.63), (11.435, -17.76), (11.414, -17.95)),
         ((1, .123, 1),)),
        (SLAB, ((11.14, -17.89), (10.91, -17.917), (10.72, -18.105), (10.44, -18.09),
                (10.19, -18.28), (10.02, -18.26), (9.83, -18.41), (9.75, -18.62)),
         ((3, .178, 2), (6, .098, 0))),
        (SLAB, ((10.17, -18.268), (10.14, -18.04), (9.906, -17.87), (9.88, -17.715)), ()),
        (SLAB, ((9.42, -18.54), (9.06, -18.67), (8.95, -18.625), (8.51, -18.86),
                (8.25, -18.94), (8.17, -19.16)), ((3, .207, 1),)),
        (DUCT, ((6.177, -18.63), (6.272, -18.87), (6.24, -19.025), (6.063, -19.079),
                (5.947, -19.21), (5.71, -19.206)), ((1, .291, 3), (3, .17, 0))),
        (DUCT, ((6.22, -19.52), (6.246, -19.674), (6.193, -19.88)), ((1, .108, 1),))),
    'north': (
        (DUCT, ((-15.29, 14.055), (-15.05, 14.011), (-14.97, 14.18),
                (-15.075, 14.265), (-15.169, 14.50)), ((2, .349, 2),)),
        (DUCT, ((-13.145, 14.12), (-13.09, 14.43), (-12.93, 14.497), (-12.804, 14.501)),
         ((1, .174, 1),)),
        (SLAB, ((-10.116, 15.58), (-9.893, 15.44), (-9.72, 15.474), (-9.622, 15.4),
                (-9.389, 15.393), (-9.035, 15.18), (-8.752, 15.226)), ((4, .265, 1),))),
    'west': (
        (SLAB, ((-21.06, -5.616), (-20.77, -5.67), (-20.19, -5.46),
                (-20.026, -5.65), (-19.71, -5.74), (-19.61, -5.946)), ((2, .147, 2),)),
        (SLAB, ((-19.47, -6.144), (-19.38, -6.286), (-19.17, -6.382),
                (-19.15, -6.48), (-19.014, -6.554)), ((2, .315, 1),))),
    'drift': (
        (SLAB, ((-6.391, -19.32), (-6.14, -19.388), (-5.916, -19.247),
                (-5.847, -19.271), (-5.74, -19.143), (-5.383, -19.119)),
         ((1, .146, 0), (3, .329, 2))),),
    'return': (
        (DUCT, ((6.016, 12.273), (6.187, 12.33), (6.226, 12.418), (6.39, 12.416)),
         ((1, .206, 2),)),
        (SLAB, ((7.015, 12.42), (7.296, 12.536), (7.844, 12.398), (8.01, 12.51),
                (8.25, 12.574)), ((2, .248, 1),))),
    'east': (
        (SLAB, ((16.71, -13.468), (16.905, -13.51), (16.994, -13.665), (17.289, -13.82),
                (17.543, -13.84), (17.992, -14.23), (18.12, -14.254)), ((3, .218, 1),)),),
}


@dataclass(frozen=True)
class Trace:
    path: tuple[complex, ...]
    height: float
    seed: float

    def sculpt(self, surface, lod):
        # The two edges flake away from the fracture. Only at a break
        # in the joint is the shell thick enough to carry a longer drip.
        section = ((1., -.44), (.76, .35), (.33, .72), (.09, .44),
                   (-.28, 1.), (-.71, .31), (-1., -.36))
        if lod:
            section = tuple(section[i] for i in ((0, 1, 3, 4, 6) if lod == 1 else (0, 4, 6)))
        points = list(self.path)
        if not lod:
            for i in reversed(range(len(self.path)-1)):
                a, b = self.path[i:i+2]
                points.insert(i+1, a+(b-a)*complex(.43, .063*sin(self.seed+i*4)))
        steps = len(points)-1
        rings, profile = [], []
        distance = 0.
        for i, p in enumerate(points):
            t = i/steps
            if i:
                distance += abs(p-points[i-1])
            tangent = points[min(i+1, steps)]-points[max(i-1, 0)]
            side = 1j*tangent/abs(tangent)
            pulse = .76+.19*sin(self.seed+17*t)+.21*cos(44*t)
            width = .006+.043*pulse*min(1., 5*t, 5*(1.-t))
            ring = []
            for u, h in section:
                a = p+side*(width*u)
                y = self.height+.007-h*width*(.85+.22*sin(11*t+5*u+self.seed))
                ring.append((a.real, y, a.imag))
            rings.append(ring)
            profile.append((distance/(2*.95), width))
        start = len(surface.points)
        surface.rings(rings, profile, self.seed, .048, 3., crosswise=True)
        for i in range(1, len(section)-1):
            surface.indices.extend((start, start+i+1, start+i))


@dataclass(frozen=True)
class Rind:
    """A narrow lip turning from the side of a strap onto its bottom."""
    path: tuple[tuple[tuple[float, float, float], float], ...]
    guide: tuple[float, float, float]
    seed: float

    def sculpt(self, surface, lod):
        self.grow(surface, lod)

    def grow(self, surface, lod):
        from make_pack import cross, difference, unit
        # The stable axis follows the flange across the bend. All three
        # levels keep the corners seated on the steel.
        knots = self.path
        n = (6, 4, 3)[lod]
        rings, profile = [], []
        distance = 0.
        for i, (p, width) in enumerate(knots):
            if i:
                distance += dist(p, knots[i-1][0])
            axis = unit(difference(knots[min(len(knots)-1, i+1)][0], knots[max(i-1, 0)][0]))
            down = unit(cross(axis, self.guide))
            across = cross(down, axis)
            ring = []
            for j in range(n):
                a = tau*j/n
                k = width*(1.+.17*cos(self.seed+3*a+39*distance))
                ring.append(tuple(x+k*(cos(a)*s+.78*sin(a)*d)
                                  for x, s, d in zip(p, across, down, strict=True)))
            rings.append(ring)
            profile.append((distance, width))
        radius = max(width for _, width in profile)
        first = len(surface.points)
        surface.rings(rings, profile, self.seed, radius, 1.15)
        for i in range(1, n-1):
            surface.indices.extend((first, first+i+1, first+i))


def _rind(origin, guide, seed, *knots):
    x, z = world(*guide)
    points = []
    for u, y, v, r in knots:
        p = complex(*world(u, v))-origin
        points.append(((p.real, y, p.imag), r))
    return Rind(tuple(points), (x, 0., z), seed)

def _feeder(origin):
    # The suspended line is held up by a 13.5 mm strap. A trace from
    # the pipe gets caught on its face and spreads along the lower edge.
    yield _rind(origin, (1, 0), 2.67,
                (11.321, 4.262, -19.118, .008), (11.337, 4.251, -19.034, .021),
                (11.306, 4.254, -18.918, .015), (11.321, 4.243, -18.866, .024),
                (11.298, 4.252, -18.772, .028), (11.273, 4.241, -18.723, .031),
                (11.261, 4.196, -18.714, .034), (11.278, 4.169, -18.716, .021))
    yield _rind(origin, (0, 1), 1.38,
                (11.084, 4.193, -18.725, .006), (11.133, 4.172, -18.717, .017),
                (11.165, 4.178, -18.723, .014), (11.214, 4.170, -18.728, .025),
                (11.263, 4.166, -18.728, .034), (11.318, 4.176, -18.722, .027),
                (11.354, 4.166, -18.732, .017), (11.391, 4.177, -18.729, .006))
    # Faint tide line at the corner of the hanger closest to the sand.
    yield _rind(origin, (0, 1), 5.4,
                (11.640, 4.309, -18.732, .006), (11.659, 4.257, -18.725, .014),
                (11.650, 4.211, -18.731, .018), (11.633, 4.183, -18.732, .027),
                (11.589, 4.174, -18.735, .014), (11.511, 4.181, -18.735, .004))
    yield _rind(origin, (0, 1), 3.3,
                (10.862, 4.291, -22.774, .007), (10.876, 4.228, -22.765, .016),
                (10.916, 4.185, -22.773, .022), (10.970, 4.165, -22.778, .036),
                (11.029, 4.175, -22.774, .019), (11.123, 4.181, -22.780, .006))
    # The second duct has a rolled rectangular hem. Follow the corner
    # from the vertical face round onto its underside, across the join.
    yield _rind(origin, (0, 1), 2.12,
                (6.314, 4.425, -20.602, .007), (6.318, 4.359, -20.588, .013),
                (6.323, 4.282, -20.611, .019), (6.314, 4.199, -20.593, .024),
                (6.328, 4.141, -20.561, .033), (6.286, 4.111, -20.544, .048),
                (6.220, 4.114, -20.530, .032), (6.143, 4.117, -20.557, .021),
                (6.029, 4.127, -20.567, .012))
    yield _rind(origin, (1, 0), .66,
                (6.276, 4.104, -21.015, .009), (6.258, 4.093, -20.957, .025),
                (6.274, 4.100, -20.902, .014), (6.263, 4.122, -20.815, .013),
                (6.273, 4.117, -20.715, .023), (6.249, 4.113, -20.630, .028),
                (6.277, 4.104, -20.561, .036), (6.265, 4.114, -20.480, .023),
                (6.218, 4.122, -20.351, .012), (6.230, 4.128, -20.228, .006))
    yield _rind(origin, (0, 1), 4.33,
                (6.343, 4.222, -20.018, .008), (6.357, 4.149, -20.034, .017),
                (6.340, 4.099, -20.050, .029), (6.295, 4.088, -20.045, .023),
                (6.172, 4.100, -20.035, .006))

    # Offsets are measured at each separate piece of metal. Most of
    # these have snapped just below the neck of the straw.
    for u, y, v, reach, width, angle in (
            (11.323, 4.268, -19.033, .074, .018, 2.1),
            (11.296, 4.268, -18.788, .124, .019, 1.2),
            (11.132, 4.191, -18.726, .062, .015, 2.9),
            (11.213, 4.191, -18.728, .084, .021, 4.2),
            (11.255, 4.191, -18.730, .087, .026, 1.7),
            (11.280, 4.191, -18.731, .066, .014, 4.3),
            (11.355, 4.191, -18.732, .072, .018, 2.5),
            (11.637, 4.191, -18.738, .091, .022, 5.6),
            (10.968, 4.192, -22.778, .142, .032, 2.8),
            (11.007, 4.192, -22.779, .095, .021, 1.2),
            (6.263, 4.110, -20.952, .056, .024, 5.2),
            (6.258, 4.134, -20.621, .096, .025, 5.1),
            (6.281, 4.134, -20.556, .198, .037, 3.2),
            (6.302, 4.134, -20.518, .175, .021, 1.8),
            (6.244, 4.134, -20.482, .119, .017, 2.3),
            (6.144, 4.134, -20.555, .082, .017, 2.1),
            (6.308, 4.109, -20.048, .154, .026, 4.6)):
        yield Deposit(complex(*world(u, v))-origin, y, reach, width, angle)


def inclusions(name, x, z):
    if name != 'salt_south':
        return
    origin = complex(x, z)
    # Just the wet lower meniscus shows through the crust on the strap.
    yield _rind(origin, (0, 1), 3.25,
                (11.183, 4.180, -18.726, .004), (11.207, 4.156, -18.713, .005),
                (11.231, 4.150, -18.710, .006), (11.256, 4.139, -18.711, .009),
                (11.274, 4.142, -18.712, .007), (11.305, 4.158, -18.715, .004),
                (11.328, 4.181, -18.726, .003))
    yield _rind(origin, (1, 0), 5.1,
                (11.254, 4.166, -18.723, .007), (11.257, 4.139, -18.717, .008),
                (11.258, 4.112, -18.722, .004), (11.254, 4.106, -18.728, .004))


def groups():
    for name, joints in _TRACKS.items():
        rng = Random('salt '+name)
        origin = complex(*world(*joints[0][1][0]))
        shapes = []
        for y, knots, sites in joints:
            path = tuple(complex(*world(u, v))-origin for u, v in knots)
            shapes.append(Trace(path, y, rng.random()*tau))
            for knot, length, count in sites:
                d = path[knot+1]-path[knot-1]
                for i in range(count+1):
                    reach = length if not i else length*rng.uniform(.28, .71)
                    q = path[knot] + d/abs(d)*(.037*((i+1)//2)*(-1)**i)
                    shapes.append(Deposit(q, y+.018, reach, rng.uniform(.013, .028),
                                          rng.random()*tau))
        if name == 'south':
            shapes.extend(_feeder(origin))
        yield 'salt_'+name, origin.real, origin.imag, shapes


def grow(surface, shape, lod):
    shape.sculpt(surface, lod)


def check_position(group, x, y, z):
    assert 3.76 < y < 4.77 and x*x + z*z < 7.5**2, (group.name, x, y, z)
