"""Lime leached through the deck. A thick old cast and much younger soda straws."""
from dataclasses import dataclass
from math import cos, dist, sin, tau
from random import Random

from garage import DUCT, SLAB, world


def _unroll(rings, tile, seed):
    """UVs in metres around a cut and along its changing profile."""
    stations = [0.]
    for first, second in zip(rings, rings[1:]):
        # A steep collar can be only a few mm lower than its predecessor
        # but several cm wider. Include that slope in the measured run.
        step = sum(dist(a, b) for a, b in zip(first, second, strict=True))
        stations.append(stations[-1] + step/len(first))
    result = []
    for ring, at in zip(rings, stations, strict=True):
        arc = [0.]
        for a, b in zip(ring, ring[1:]+ring[:1], strict=True):
            arc.append(arc[-1]+dist(a, b))
        # Centre each row independently so the narrowing lip gathers
        # into the same patch of stone instead of stretching one tile
        # all the way around a millimetre-wide rim.
        v = .5+.27*cos(seed) + (at-.5*stations[-1])/tile
        u = .5+.32*sin(seed) - .5*arc[-1]/tile
        result.append([(u+d/tile, v) for d in arc])
    return result


def _edge(v):
    # Old pour joint above the east lane. Its rolled lip breaks back into
    # the shell at the dry ends. Measurements in the ventilation frame.
    u = 20.25 + .24*v + .019*sin(8*v) + .008*cos(28*v)
    y = 3.34 + .088*(v+2.55) + .013*sin(9*v) + .007*cos(41*v)
    return u, y + max(0., -2.54-v, v-.27)**2*2.7


@dataclass(frozen=True)
class Cast:
    origin: complex

    def sculpt(self, mesh, lod):
        # The water track is very narrow. Leave a chipped shelf in front
        # and a shallow undercut just behind the line of the long straws.
        steps = (96, 48, 24)[lod]
        rings, profile = [], []
        for i in range(steps+1):
            t = i/steps
            v = .62-3.49*t
            u, y = _edge(v)
            w = .136 + .029*sin(15*v) + .015*sin(54*v)
            chip = .013*sin(63*v) + .008*cos(101*v)
            section = [(1.48*w, 4.42), (1.3*w, y+.285+chip), (1.07*w, y+.133),
                       (1.13*w, y+.085+chip), (.92*w, y+.068+chip),
                       (.87*w, y+.017+chip), (.51*w, y+.012-chip),
                       (.12*w, y), (-.25*w, y+.024), (-.59*w, y+.011+chip),
                       (-1.07*w, y+.086), (-1.82*w, y+.31-chip), (-1.35*w, 4.42)]
            if lod:
                section = [section[k] for k in (0, 2, 5, 7, 9, 11, 12)]
            else:
                # The original pour joint is straight at its head.
                # A line of shell-like scales breaks across the flank
                # where the thicker old sheet folds under the slab.
                scale = (.5+.5*cos(8.7*v+.63*sin(19*v)))**3
                roll = .93+.21*scale+.076*cos(37*v)
                edge = .34+.087*sin(12*v)
                section.insert(1, (w*(1.21+.23*scale), 4.42-edge*(4.42-section[1][1])))
                section.insert(-1, (-1.47*w*roll, 4.42-.56*(4.42-section[-2][1])))
            ring = []
            for du, h in section:
                p = complex(*world(u+du, v)) - self.origin
                ring.append((p.real, h, p.imag))
            rings.append(ring)
            profile.append((t, w))
        mesh.rings(rings, profile, 3.76, .2, 3.49, crosswise=True,
                   profile_uv=_unroll(rings, .70, 3.76))


@dataclass(frozen=True)
class Straw:
    point: complex
    height: float
    length: float
    seed: float
    embed: float

    def sculpt(self, mesh, lod):
        if self.length < (0., .08, .23)[lod]:
            return
        s, length = self.seed, self.length
        r = (.0046 + .0013*sin(7*s) + .0007*cos(s)) * (1. if length < .26 else 1.26)
        w = min(.068, .024+.19*length)*(.91+.24*cos(3*s))
        collar = min(.55*length, .034+.021*sin(s)**2)
        # A broad crust pinches into a tube of constant bore. A small
        # raised rim and a recessed opening catch grazing light at its end.
        # Successive menisci leave a fine rolled rim. The deeper mouth
        # of an older tube is wider and slightly less even.
        lip = 1.14+.12*sin(2.7*s)
        section = [(-self.embed, .62*w), (-.008, w*.95), (.46*collar, .55*w),
                   (.71*collar, .34*w), (collar, 1.28*r), (length-.009, .94*r),
                   (length, lip*r), (length-.0013, r*.70), (length-.012, .51*r)]
        if lod or length < .11:
            section = [section[k] for k in (0, 2, 4, 6)]
        n = (6, 5, 4)[lod] if length > .18 else 4
        rings, profile = [], []
        for depth, radius in section:
            f = max(0., depth/length)
            drift = f*.008*complex(cos(s), sin(2*s))
            drift += sin(f*tau*.5)*min(.009, .03*length)*complex(sin(3*s), cos(s))
            ring = []
            for i in range(n):
                a = s + tau*i/n
                lump = 1. + (.19 if depth < collar else .036)*cos(3*a + s + 5*f)
                p = self.point + drift + radius*lump*complex(cos(a), sin(a))
                ring.append((p.real, self.height-depth, p.imag))
            rings.append(ring)
            profile.append(((depth+self.embed)/(length+self.embed), radius))
        mesh.rings(rings, profile, s, w, length, tip_normal=-1,
                   profile_uv=_unroll(rings, .56, s))


@dataclass(frozen=True)
class Flute:
    """Fold of sinter eroded down one side, with a recurved glassy edge."""
    root: complex
    axis: complex
    crown: float
    foot: float
    width: float
    turn: float
    seed: float

    def sculpt(self, mesh, lod):
        w, s = self.width, self.seed
        if w < (0., .039, .077)[lod]:
            return
        length = self.crown - self.foot
        # The cut varies down the same flutes. Only the thin outer edge
        # remains at the foot, curling back towards the next drop.
        # The ledge wanders along the row. Below it a rounded bead
        # ends each split blade, 4–12 mm across the narrow dimension.
        ledge = .59+.068*sin(2.1*s)
        lip = max(.0045/w, .069)
        section = ((0., .98), (.14, 1.21), (.29, .96), (.41, .83),
                   (ledge-.061, .52), (ledge, .63+.064*cos(s)),
                   (ledge+.064, .43), (.767, .31), (.834, .225),
                   (.91, .195), (.975, lip*1.35), (1., lip))
        if lod:
            section = [section[k] for k in ((0, 2, 4, 6, 8, 10, 11) if lod == 1
                                             else (0, 3, 6, 9, 11))]
        n = (16, 10, 7)[lod] if w > .08 else (9, 7, 5)[lod]
        rings = []
        for t, r in section:
            bend = self.turn*(.43*sin(5*t)+1.15*t**7)
            roll = .41*t*sin(s) + .17*sin(5*t+s)
            line = self.axis*complex(cos(roll), sin(roll))
            centre = self.root + self.axis*complex(bend, .21*w*sin(s+5*t))
            ring = []
            for i in range(n):
                a = tau*i/n
                # Keep the original root. A second fine groove turns
                # out of the first along the sheltered half of the lip.
                channel = cos(5*a-.8*t+s+.52*sin(3*a+s)*t)
                chip = sin(8*a+s+25*t)
                tooth = (.204*channel+.074*chip+.085*sin(s-3*a-8*t))
                radius = w*r*(1.+tooth*(1.-.73*t**7))
                p = centre + line*(radius*complex(cos(a), .51*sin(a)))
                h = self.crown - length*t + w*.098*sin(t*tau*.5)*(channel-chip)
                ring.append((p.real, h, p.imag))
            rings.append(ring)
        mesh.rings(rings, section, s, w, length, tip_normal=-1,
                   profile_uv=_unroll(rings, .56, s))


@dataclass(frozen=True)
class Crust:
    """Shallow, interrupted deposit along the underside of a wet flange."""
    centre: complex
    span: float
    seed: float
    axis: complex = complex(*world(0, 1))
    level: float = DUCT

    def sculpt(self, mesh, lod):
        if lod == 2:
            return
        n = 16 if not lod else 7
        axis = self.axis
        rings, profile = [], []
        for j in range(n+1):
            t = j/n
            s = self.seed + 11*t
            wet = sin(t*tau*.5)
            p = self.centre + axis*complex((t-.5)*self.span, .016*sin(s))
            w = wet*(.053+.017*sin(4*s)+.018*cos(s))+.006
            depth = (.019+.016*cos(s*3))*wet
            ring = []
            for du, h in ((-.97, .024), (-.83, .003), (-.41, -.71*depth),
                          (-.13, -depth), (.34, -.56*depth), (.92, .002), (.83, .024)):
                q = p+axis*complex(0, -du*w)
                ring.append((q.real, self.level+h+.01*(1-wet), q.imag))
            rings.append(ring)
            profile.append((t, w))
        mesh.rings(rings, profile, self.seed, .06, self.span, crosswise=True,
                   profile_uv=_unroll(rings, .56, self.seed))


def _flutes(origin, crown, sites):
    for u, v, foot, w, turn, seed in sites:
        p = complex(*world(u, v)) - origin
        axis = complex(*world(sin(seed*.28)*.36, 1.))
        yield Flute(p, axis, crown, foot, w, turn, seed)


# v, reach of the principal drip, number of shorter neighbours.
_JOINT = ((-2.49, .136, 2), (-2.38, .091, 1), (-2.25, .168, 4),
          (-2.12, .427, 6), (-2.075, .328, 1), (-1.98, .389, 3),
          (-1.875, .104, 2), (-1.73, .155, 1), (-1.42, .124, 3),
          (-1.35, .406, 2), (-1.17, .407, 3), (-.949, .217, 1),
          (-.74, .087, 2), (-.625, .276, 5), (-.46, .134, 1),
          (-.235, .084, 2), (-.067, .198, 4), (.009, .446, 4),
          (.156, .061, 2), (.33, .237, 2))


def strands():
    # Seen edge-on against the unlit slab, a few hollow filaments are
    # all that link the heavily encrusted parts of a run. Origins and
    # directions in the ventilation frame, offsets and lengths in metres.
    # Each short line has its own dark interruption and one longer point.
    along = complex(*world(1., 0.))
    across = complex(*world(0., 1.))
    for name, u, v, axis, level, runs in (
            ('turn', -15.097, .94, across, DUCT, (
                (-.53, .37, ((-.09, .25), (-.03, .44), (.073, .08))),
                (.18, .64, ((-.22, .09), (-.08, .68), (-.032, .23), (.14, .12))),
                (.72, .19, ((.01, .16),)))),
            ('radio', -12.834, 9.91, across, DUCT, (
                (-.72, .18, ((.02, .19),)),
                (-.27, .49, ((-.14, .13), (.04, .32), (.09, .76), (.16, .15))),
                (.44, .36, ((-.06, .46), (.03, .38), (.09, .064))))),
            ('trolley', 11.19, -5.255, along, DUCT, (
                (-.81, .58, ((-.14, .15), (-.065, .43), (.044, .628), (.09, .29), (.19, .07))),
                (-.29, .20, ((-.024, .17),)),
                (.46, .74, ((-.17, .082), (.11, .33), (.173, .084), (.24, .26))),
                (1.02, .19, ((.037, .105),)))),
            ('ward', -.47, -14.81, along, SLAB, (
                (-1.12, .39, ((-.12, .48), (-.037, .22), (.02, .13))),
                (-.48, .24, ((-.02, .37),)),
                (.41, .61, ((-.18, .19), (-.04, .61), (.041, 1.08), (.10, .49), (.21, .14))),
                (.91, .21, ((-.01, .097),))))):
        rng = Random('duct edge/'+name)
        shapes = []
        for at, span, drops in runs:
            shapes.append(Crust(axis*at, span, rng.random()*tau, axis, level))
            for offset, length in drops:
                root = axis*complex(at+offset, rng.uniform(-.021, .021))
                shapes.append(Straw(root, level-.014, length, rng.random()*tau, .05))
        yield 'straw_'+name, *world(u, v), shapes


def groups():
    yield from strands()
    rng = Random(231)
    east = complex(*world(20., -1.1))
    shapes = [Cast(east)]
    for v, length, count in _JOINT:
        for i in range(count+1):
            at = v + (.022*((i+1)//2)*(-1)**i if i else 0.)
            u, h = _edge(at)
            p = complex(*world(u+rng.uniform(-.041, .063), at))
            reach = length if not i else .034 + rng.random()**2*min(.17, length*.69)
            shapes.append(Straw(p-east, h, reach, rng.random()*tau, .212))
    # A torn row breaks the very straight cone behind the bright joint.
    shapes.extend(_flutes(east, 3.83, (
        (19.131, -2.163, 3.065, .089, .034, 1.92),
        (19.114, -2.092, 3.127, .05, -.011, .9),
        (19.164, -2.044, 3.219, .039, .026, 5.2))))
    yield 'straw_deck', east.real, east.imag, shapes

    # Under the return vent the lime breaks into separate little pockets
    # clinging to the stone skirts, with a dry break above the pillar.
    centre = complex(*world(7.1, 4.1))
    shapes = []
    for u, v, h, reach, count in (
            (6.28, 2.24, 4.11, .219, 4), (6.63, 3.09, 3.339, .366, 5),
            (6.61, 3.31, 3.375, .231, 3), (6.63, 3.70, 3.918, .793, 7),
            (6.64, 3.89, 4.111, .482, 2), (6.71, 5.425, 4.108, .326, 4),
            (6.71, 5.79, 4.106, .709, 4), (6.69, 5.93, 4.11, .428, 2)):
        for i in range(count+1):
            du = rng.uniform(-.048, .034) if i else 0.
            dv = (.029 + .007*sin(i+v))*((i+1)//2)*(-1)**i
            p = complex(*world(u+du, v+dv))
            length = reach*(.15+.68*rng.random()**1.5) if i else reach
            shapes.append(Straw(p-centre, h, length, rng.random()*tau, DUCT+.095-h))
    # Companion blades grow into the deep crease to the left of the
    # vent. The long knife curls out of the cluster below the last lip.
    shapes.extend(_flutes(centre, DUCT+.115, (
        (6.674, 2.657, 3.325, .095, -.039, 3.7),
        (6.623, 2.712, 3.189, .05, -.062, 2.1),
        (6.688, 2.804, 2.998, .105, -.031, .3),
        (6.597, 2.904, 3.073, .045, .025, 5.2),
        (6.674, 2.97, 3.167, .063, -.039, .66),
        (6.665, 3.174, 3.081, .074, -.021, 4.9),
        (6.484, 3.4, 3.147, .082, -.074, 5.5),
        (6.393, 3.528, 2.949, .173, .132, 3.08),
        (6.523, 3.557, 3.097, .069, -.058, 5.89),
        (6.524, 3.636, 3.343, .055, .025, .49),
        (6.47, 3.872, 3.274, .059, -.031, 3.58))))
    for u, v, span, seed in ((6.63, 3.87, .381, 1.73), (6.70, 5.427, .471, 1.1),
                              (6.68, 5.842, .568, 4.19), (6.64, 5.916, .227, 2.86)):
        shapes.append(Crust(complex(*world(u, v))-centre, span, seed))
    yield 'straw_return', centre.real, centre.imag, shapes


def grow(mesh, shape, lod):
    shape.sculpt(mesh, lod)


def check_position(group, x, y, z):
    assert 2.92 < y < 4.77 and x*x + z*z < 2.25**2, (group.name, x, y, z)
