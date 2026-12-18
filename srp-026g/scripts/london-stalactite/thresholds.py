"""Calcite drapery on the broken edges of the two entrance slabs."""
from dataclasses import dataclass
from math import cos, dist, sin, tau
from random import Random

from garage import C, S, world
from lamina import seam
import relief
from terraces import RAMPS


@dataclass(frozen=True)
class Fold:
    centre: tuple[float, float]
    top: float
    foot: float
    span: float
    depth: float
    bearing: float
    phase: float


def clearance(west, u, v):
    # The sand slopes across the ramp as well as up it. Raise the exposed
    # hem towards daylight and over the banks using the floor surveys.
    side = 'west' if west else 'east'
    p = complex(*world(-u if west else u, v))
    survey = min(RAMPS[side], key=lambda b: abs(p-b.center))
    bed = survey.altitude(p)
    if west:
        line = 3.07 + .215*max(0., u-28.) + .13*abs(v-1.6)
    else:
        line = 2.92 + .19*max(0., u-30.) + .19*max(0., u-33.) + .095*abs(v)
    return min(5.41, max(line, bed+2.065))


# From the exposed reinforcement the accretion builds towards one
# shoulder, curling and narrowing across the underside of the slab.
# Each profile is a separate sheet. Knots are (outward, across, lower edge).
WEST_CURTAINS = (
    (.31, 5.21, ((31.48, .92, 4.90), (31.77, 1.81, 4.33), (32.31, 2.88, 4.12),
                  (32.57, 3.65, 4.26), (32.40, 4.45, 4.70))),
    (.43, 4.99, ((28.54, .38, 4.51), (29.56, 1.24, 4.24), (30.48, 2.13, 3.78),
                  (31.47, 3.23, 3.66), (31.63, 3.85, 4.08), (31.41, 4.73, 4.45))),
    (.51, 4.98, ((27.46, 1.11, 4.27), (28.14, 2.53, 3.74), (29.86, 3.17, 3.44),
                  (30.50, 3.91, 3.91), (30.14, 4.85, 3.45), (29.12, 5.37, 3.01))),
    (.44, 4.94, ((26.53, 1.84, 4.43), (27.14, 3.07, 3.24), (28.43, 3.65, 3.09),
                  (28.47, 4.67, 3.64), (27.52, 5.26, 3.21))),
    (.37, 5.04, ((31.68, -.94, 4.03), (31.24, -.25, 4.19), (30.19, .21, 4.61))),
    (.61, 4.97, ((29.89, -1.14, 3.91), (28.66, -.86, 3.43), (27.58, -.21, 4.17),
                  (26.77, .98, 4.32), (26.45, 1.57, 4.62))),
    # The outboard pleats reach the sand just outside the clear passage.
    (.34, 5.08, ((30.38, 5.00, 4.12), (31.08, 5.06, 3.27), (32.14, 5.26, 3.04),
                  (32.91, 5.24, 3.63), (33.95, 5.30, 3.31), (34.68, 5.31, 4.35))),
    (.235, 5.01, ((30.42, 4.89, 4.52), (31.64, 4.96, 3.74), (32.13, 4.96, 3.31),
                   (32.78, 4.95, 4.13), (33.62, 4.99, 3.72))),
)

EAST_CURTAINS = (
    (.39, 5.10, ((34.38, 3.17, 4.41), (34.13, 2.16, 4.13), (33.55, .91, 4.19),
                  (32.64, -.32, 4.56))),
    (.50, 5.04, ((33.04, 3.00, 3.46), (32.92, 2.02, 3.85), (32.56, .92, 3.67),
                  (32.12, .29, 4.35), (31.59, -.71, 4.48))),
    (.46, 4.98, ((30.26, 2.89, 3.08), (31.00, 2.21, 3.34), (31.28, 1.11, 3.07),
                  (30.92, .23, 3.87), (30.13, -.38, 4.38))),
    (.49, 4.92, ((28.65, 2.96, 3.87), (29.35, 2.01, 3.29), (29.44, .96, 3.87),
                  (28.72, .06, 3.94))),
    (.42, 4.96, ((33.36, -1.08, 4.62), (34.11, -1.98, 4.13), (34.61, -2.86, 4.21))),
    (.55, 4.97, ((31.29, -1.36, 4.14), (32.72, -2.03, 3.72), (32.77, -3.16, 3.31))),
    (.50, 4.89, ((28.03, -.93, 4.17), (29.12, -1.94, 3.64), (30.81, -2.24, 3.87),
                  (31.12, -3.08, 3.47))),
    (.218, 5.13, ((34.79, 3.01, 4.42), (34.02, 2.98, 3.26), (33.25, 3.00, 3.48),
                   (32.18, 2.9, 3.92), (30.92, 2.9, 4.61))),
)


@dataclass(frozen=True)
class Curtain:
    width: float
    height: float
    path: tuple[tuple[float, float, float], ...]
    phase: float
    sign: int
    origin: float

    def steps(self, lod):
        return (len(self.path)-1)*(40, 20, 10)[lod]

    def samples(self, lod):
        steps = self.steps(lod)
        # Skip a station only where the lower edge already follows the
        # chord. Keep all twenty potential mid-range stations per span
        # and the finer scallops that stand proud of them by over 12 mm.
        lip = [next(self.section(i/steps, ((.087, .944),))) for i in range(steps+1)]
        keep = [0]
        limit = (.012, .044, .085)[lod]
        for i in range(1, steps, 2):
            (a, u), (p, h), (b, v) = lip[i-1:i+2]
            if abs(p-.5*(a+b))**2 + (h-.5*(u+v))**2 > limit**2:
                keep.append(i)
            keep.append(i+1)
        return keep

    def edge(self, t):
        d = t*(len(self.path)-1)
        i = min(int(d), len(self.path)-2)
        f = d-i
        prev = self.path[max(i-1, 0)]
        after = self.path[min(i+2, len(self.path)-1)]
        # Round each turn through the surveyed knots. Both faces and
        # every dependent straw use this same centreline and tangent.
        def segment(k):
            x, y = self.path[i][k], self.path[i+1][k]
            l, r = .46*(y-prev[k]), .46*(after[k]-x)
            a, b = 3*(y-x)-2*l-r, 2*(x-y)+l+r
            return x+f*(l+f*(a+f*b)), l+f*(2*a+3*f*b)
        (u, tx), (v, tz), (h, _) = map(segment, range(3))
        axis = complex(*world(self.sign*tx, tz))
        across = 1j*axis/abs(axis)
        p = complex(*world(self.sign*(u-self.origin), v))

        # Grow out of an irregular fracture. At the ends only a trace
        # of crust remains. Larger teeth build up at a few drainage lows.
        s = self.phase
        a = d*11.7 + .84*cos(7*d) + s
        rib = .62*sin(a) + .29*cos(2.07*a) + .105*sin(3.72*a+s)
        taper = min(1., 5.*min(t, 1.-t))**.61
        crease = self.width*(.41*sin(4*d+s) + .23*rib)
        bulk = self.width*(.35+.078*sin(5*d)+.072*rib)*(.28+.72*taper)
        top = self.height + .038*cos(7*d+s)
        drop = self.height - h
        bite = max(0., cos(1.29*a+.74*sin(a)))**4
        depth = (.57 + .19*sin(4.7*d+s) + .14*rib + .156*bite)*drop
        foot = top - .095 - taper*max(.028, depth)
        return p, across, top, max(3.017, foot), crease, bulk

    def section(self, t, profile):
        p, across, top, base, crease, bulk = self.edge(t)
        d = t*(len(self.path)-1)
        for side, drop in profile:
            # Fracture the shoulder back into the slab, then fan it out
            # into stepped scales. Let the individual drip edges hang
            # plumb instead of pulling the whole mass into a wave.
            a = d*23 + .86*sin(d*13) + self.phase + .51*drop
            fissure = .72*sin(a) + .28*cos(2.09*a+2.6*side)
            collar = max(0., cos(18*drop+1.15*sin(a)+self.phase))**3
            offset = crease*(.53+.25*drop) + bulk*side*(1.+.22*fissure+.092*collar)
            q = p + across*offset
            u = self.origin + self.sign*(q.real*C-q.imag*S)
            v = q.real*S+q.imag*C
            # The same furrow winds round the bottom. Keep the two
            # faces close in height where they roll into the edge.
            y = top + drop*(base-top) + .018*sin(39*d+side) + .011*cos(67*d+6*drop)
            if (-.52 < v < 4.74 if self.sign < 0 else -2.4 < v < 2.76):
                y = max(y, clearance(self.sign < 0, u, v)-.039)
            yield q, max(2.97, y)

    def grow(self, surface, lod):
        # Rolled, re-entrant haunch, pendant lobe and folded tip. The
        # source seam closes against the concrete above the player.
        section = ((1.24, .011), (1.54, .117), (1.33, .188), (.92, .23),
                   (1.03, .31), (.86, .412), (.61, .479), (.49, .633),
                   (.38, .694), (.37, .759), (.182, .824), (.087, .944),
                   (.075, .984), (0., 1.), (-.117, .961), (-.188, .831),
                   (-.321, .708), (-.35, .571), (-.69, .498), (-.77, .381),
                   (-.695, .297), (-1.14, .204), (-1.39, .127), (-.98, .015))
        # Every return around the narrow tip survives up close. The
        # upper shoulders turn under the concrete in broader facets.
        # Measure the full cut below before omitting any of its rows.
        keep = ((0, 1, 3, 4, 5, 7, 9, 10, 11, 12, 13, 14, 15, 17, 18, 21, 23),
                (0, 1, 3, 5, 7, 9, 11, 13, 15, 18, 21, 23),
                (0, 2, 6, 11, 13, 17, 22))[lod]
        count = self.steps(lod)
        rings, profile, mapping = [], [], []
        # Integrate the same fine spine at all distances. The transverse
        # coordinate measures both sides from the low point, never from
        # an arbitrary number of sides on the coarser mesh.
        points = [self.edge(i/self.steps(0))[0] for i in range(self.steps(0)+1)]
        runs = [0.]
        for a, b in zip(points, points[1:]):
            runs.append(runs[-1]+abs(b-a))
        for i in reversed(self.samples(lod)):
            t = i/count
            ring = [(p.real, y, p.imag) for p, y in self.section(t, section)]
            arc = [0.]
            for a, b in zip(ring, ring[1:]):
                arc.append(arc[-1]+dist(a, b))
            station = runs[i*self.steps(0)//count]
            u = .33*sin(self.phase)+(.5*runs[-1]-station)/.70
            v = .37*cos(self.phase)+(self.height-ring[13][1]-.54)/.70
            uv = [(-v+(arc[13]-arc[k])/.70, u) for k in reversed(keep)]
            uv.append((uv[-1][0]+dist(ring[0], ring[keep[-1]])/.70, u))
            rings.append([ring[k] for k in reversed(keep)])
            mapping.append(uv)
            profile.append((1.-t, self.width))
        start = len(surface.points)
        surface.rings(rings, profile, self.phase, self.width, 2.25,
                      profile_uv=mapping, crosswise=True)
        for i in range(1, len(keep)-1):
            surface.indices.extend((start, start+i+1, start+i))


@dataclass(frozen=True)
class Fringe:
    fold: Curtain
    start: float
    end: float
    radius: float = .029

    def grow(self, surface, lod):
        steps = self.fold.steps(lod)
        # Bind the luminous seam to the surviving stations on the lip.
        first, last = round(steps*self.start), round(steps*self.end)
        indices = [i for i in self.fold.samples(lod) if first <= i <= last]
        trace = []
        for i in indices:
            t = i/steps
            (p, y), = self.fold.section(t, ((.087, .944),))
            trace.append((p, y))
        seam(surface, trace, self.radius, self.fold.phase)
        if not lod:
            # Specks of a second line show above the folded lip where
            # the pale layer has chipped through on its exposed face.
            for j in range(1, len(trace)-3, 7):
                raised = []
                for i in range(j, j+4):
                    # Interpolate between two actual edge vertices so
                    # the flecks stay on the face even at a skipped row.
                    p, y = trace[i]
                    (q, h), = self.fold.section(indices[i]/steps, ((.182, .824),))
                    raised.append((.5*(p+q), .5*(y+h)))
                seam(surface, raised, self.radius*.54, self.fold.phase+j)


def drapes(west):
    path = WEST_CURTAINS if west else EAST_CURTAINS
    for i, (width, height, knots) in enumerate(path, 2):
        yield Curtain(width, height, knots, 4.71*i + (.3 if west else 2.3),
                      -1 if west else 1, 31. if west else 33.)


def inclusions(name, x, z):
    west = name == 'lip_west'
    yield from relief.inclusions(west)
    folds = tuple(drapes(west))
    for i, start, end in (((0, .26, .58), (1, .46, .71), (1, .76, .9), (2, .18, .42), (7, .18, .55))
                          if west else ((0, .13, .57), (1, .23, .42), (2, .21, .53), (5, .32, .77), (7, .17, .39))):
        yield Fringe(folds[i], start, end, .016)


# Casts of water tracks on the shattered slab. The rolled edge at the
# large west opening is only a palm's breadth thick beside the bare rods.
# On the east the water follows the long inclined break above the cargo.
# Each knot gives outward distance, transverse offset, height and half width.
_CASTS = {
    'west': (
        (1-.32j, ((34.34, 4.31, 5.57, .025), (34.44, 4.27, 5.49, .113),
                  (34.42, 4.23, 5.407, .057), (34.33, 4.19, 5.32, .084),
                  (34.25, 4.16, 5.236, .023), (34.23, 4.16, 5.17, .006))),
        (1-.46j, ((34.35, 4.59, 5.50, .031), (34.46, 4.68, 5.38, .117),
                  (34.69, 4.77, 5.244, .149), (34.79, 4.78, 5.11, .129),
                  (34.84, 4.82, 4.94, .091), (34.86, 4.80, 4.79, .068),
                  (34.83, 4.79, 4.64, .017), (34.83, 4.79, 4.55, .004))),
        (1-.59j, ((33.86, 3.62, 5.52, .026), (34.03, 3.70, 5.39, .179),
                  (34.02, 3.68, 5.26, .125), (33.81, 3.61, 5.16, .155),
                  (33.64, 3.58, 5.04, .058), (33.58, 3.56, 4.85, .006))),
        (1-.44j, ((33.37, 2.67, 5.49, .033), (33.54, 2.67, 5.39, .114),
                  (33.48, 2.55, 5.24, .216), (33.41, 2.47, 5.14, .108),
                  (33.27, 2.46, 5.01, .104), (33.19, 2.47, 4.89, .055),
                  (33.16, 2.44, 4.70, .020), (33.16, 2.44, 4.59, .004))),
        (1-.15j, ((33.31, .26, 5.54, .021), (33.37, .25, 5.43, .092),
                  (33.33, .29, 5.35, .068), (33.16, .34, 5.16, .124),
                  (33.01, .31, 5.03, .088), (32.91, .30, 4.94, .025),
                  (32.92, .31, 4.72, .005))),
        (1j, ((35.63, -.93, 5.40, .037), (35.61, -.69, 5.33, .15),
              (35.56, -.64, 5.17, .11), (35.54, -.62, 5.04, .073),
              (35.47, -.65, 4.94, .116), (35.44, -.66, 4.77, .074),
              (35.46, -.69, 4.68, .022), (35.46, -.69, 4.57, .005))),
        (1j, ((36.25, -1.02, 5.385, .032), (36.14, -.84, 5.34, .131),
              (36.11, -.67, 5.20, .098), (36.08, -.64, 5.035, .063),
              (36.01, -.633, 4.86, .103), (36.02, -.68, 4.75, .019),
              (36.01, -.68, 4.66, .005))),
    ),
    'east': (
        (1+.19j, ((36.41, -1.39, 5.56, .023), (36.63, -1.45, 5.48, .182),
                  (36.59, -1.43, 5.38, .113), (36.42, -1.38, 5.22, .163),
                  (36.17, -1.37, 5.13, .073), (36.07, -1.35, 5.01, .018),
                  (36.07, -1.33, 4.94, .004))),
        (1-.32j, ((34.95, .38, 5.48, .021), (35.15, .41, 5.36, .088),
                  (35.11, .39, 5.25, .127), (35.04, .48, 5.07, .165),
                  (34.96, .53, 4.98, .13), (34.91, .52, 4.86, .061),
                  (34.90, .54, 4.73, .015), (34.90, .54, 4.65, .005))),
        (1-.26j, ((35.31, 1.43, 5.58, .048), (35.54, 1.54, 5.45, .133),
                  (35.45, 1.51, 5.31, .091), (35.28, 1.46, 5.19, .104),
                  (35.03, 1.52, 5.085, .072), (34.97, 1.53, 4.92, .014),
                  (34.97, 1.53, 4.84, .004))),
        (-1j, ((37.56, 3.36, 5.41, .033), (37.57, 3.13, 5.29, .137),
               (37.48, 3.12, 5.17, .163), (37.39, 3.15, 5.04, .094),
               (37.41, 3.22, 4.91, .128), (37.41, 3.28, 4.79, .042),
               (37.40, 3.29, 4.63, .007))),
        (1j, ((37.94, -2.80, 5.36, .027), (37.87, -2.63, 5.29, .098),
              (37.79, -2.53, 5.16, .153), (37.74, -2.51, 5.033, .115),
              (37.78, -2.53, 4.92, .063), (37.76, -2.55, 4.76, .027),
              (37.76, -2.56, 4.62, .006))),
    ),
}


@dataclass(frozen=True)
class Cast:
    face: complex
    path: tuple
    phase: float

    def sculpt(self, surface, lod):
        # A chipped mineral lamina with a split front and a deeper rib
        # on one side. The two sides converge into a single thin drip.
        section = ((.38, -.91), (.54, -.58), (.22, -.31), (.59, -.21),
                   (.35, .13), (.68, .38), (.31, .81), (.0, 1.),
                   (-.48, .58), (-.62, -.54), (-.07, -1.))
        if lod:
            section = section[::2] if lod == 1 else (section[0], section[5], section[7], section[9])
        rings, profile = [], []
        for i, (p, y, w) in enumerate(self.path):
            t = i/(len(self.path)-1)
            ring = []
            for u, v in section:
                flake = 1+.17*sin(6*v+15*t+self.phase) + .13*cos(13*u+29*t)
                q = p + self.face*w*complex(u*flake*.62, v*.8)
                ring.append((q.real, y+.14*w*sin(6*v+22*t+self.phase), q.imag))
            rings.append(ring)
            profile.append((t, w))
        start = len(surface.points)
        surface.rings(rings, profile, self.phase, .14, self.path[0][1]-self.path[-1][1])
        for i in range(1, len(section)-1):
            surface.indices.extend((start, start+i+1, start+i))


# The first trace of seepage is the narrow broken line on the intact
# soffit. It splits beside the open joint, then coalesces into curtains.
# The shorter, steeper west branches follow the raked edge by the wreck.
_JOINTS = {
    'west': (
        ((29.22, -.46, .22), (28.91, -.29, .41), (28.76, -.18, .64),
         (28.61, -.19, .28), (28.48, .016, .4), (28.25, .088, .71),
         (28.12, .23, .79), (27.76, .35, 1.), (27.43, .81, .21)),
        ((28.48, .025, .24), (28.45, .23, .45), (28.37, .31, .3),
         (28.39, .46, .53), (28.21, .71, .32), (28.22, .89, .14))),
    'east': (
        ((30.66, -.64, .18), (30.40, -.86, .28), (30.24, -.82, .22),
         (29.95, -1.05, .54), (29.78, -1.07, .36), (29.47, -1.32, .78),
         (29.34, -1.28, .62), (29.14, -1.47, 1.), (28.84, -1.51, .28)),
        ((29.47, -1.32, .32), (29.28, -1.21, .36), (29.17, -1.03, .15),
         (28.71, -.97, .44), (28.49, -.83, .24), (28.17, -.78, .09))),
}


@dataclass(frozen=True)
class Joint:
    path: tuple
    phase: float

    def sculpt(self, surface, lod):
        rings, profile = [], []
        section = ((1., 0.), (.56, .64), (.42, .41), (0., 1.), (-.41, .83), (-1., 0.))
        if lod:
            section = (section[0], section[1], section[3], section[-1])
        for i, (p, y, w) in enumerate(self.path):
            t = i/(len(self.path)-1)
            along = self.path[min(i+1, len(self.path)-1)][0]-self.path[max(0, i-1)][0]
            width = 1j*along/abs(along)*(.01+.104*w)
            ring = []
            for u, v in section:
                a = p+width*u
                h = y+.022 - v*(.025 + w*(.105+.029*cos(i+self.phase+5*u)))
                ring.append((a.real, h, a.imag))
            rings.append(ring)
            profile.append((t, w))
        start = len(surface.points)
        surface.rings(rings, profile, self.phase, .08, 1.65)
        for i in range(1, len(section)-1):
            surface.indices.extend((start, start+i+1, start+i))
        if lod == 2:
            return

        # A few milk-white soda straws from the wetted fault itself.
        # Leave the shallower, hairline stretches between the leaks bare.
        rng = Random(self.phase)
        for p, y, w in self.path:
            if w < .42:
                continue
            for j in range(1+int(w*5)):
                s = rng.random()*tau
                length = w*rng.uniform(.14, .43)
                radius = rng.uniform(.009, .021) if j else .039*w
                if lod and j:
                    continue
                q = p + .058*w*complex(cos(s), sin(s))
                rings = []
                profile = ((0., 1.), (.34, .68), (.82, .25), (.96, .31), (1., .07))
                for t, r in profile:
                    ring = []
                    for k in range(4):
                        a = s + .25*k*tau
                        f = q + radius*complex(cos(a)*r+.31*t, sin(a)*r)
                        ring.append((f.real, y+.019-t*length, f.imag))
                    rings.append(ring)
                surface.rings(rings, profile, s, radius, length)


# The lower surfaces of individual exposed rods in the two broken slabs.
# The furthest bent ends remain bare. All heights are measured above datum.
_IRON = {
    'west': ((33.589, .694, 4.995, .193), (33.104, 1.642, 5.348, .138),
             (33.098, 1.324, 5.169, .291), (33.405, 2.159, 5.061, .197),
             (33.324, -.680, 5.030, .167), (33.462, 1.858, 5.105, .256),
             (33.762, 3.100, 5.302, .11), (34.205, 3.762, 5.130, .094)),
    'east': ((35.344, .321, 5.057, .131), (35.414, 2.406, 5.334, .172),
             (35.676, 1.669, 5.024, .189), (35.332, .676, 5.349, .251),
             (35.329, .946, 5.036, .168), (35.676, .173, 5.082, .214),
             (36.145, -.514, 5.267, .083), (36.727, -1.462, 5.305, .12),
             (36.542, -1.263, 5.250, .196)),
}


@dataclass(frozen=True)
class Deposit:
    point: complex
    top: float
    length: float
    radius: float
    seed: float

    def sculpt(self, surface, lod):
        if self.length < (0., .183, .32)[lod]:
            return
        s, r = self.seed, self.radius
        # A shell of broken scale at the leak, pinched into a nearly
        # cylindrical tail. Shallow deposits end in just the flaked rim.
        neck = min(.67, 1.21*r/self.length)
        tube = min(.36, (.0048+.0016*cos(3*s))/r)
        section = ((0., .81), (.29*neck, 1.15), (.48*neck, .72),
                   (.79*neck, .59), (neck, tube*1.35),
                   (.957, tube), (1., tube*1.12))
        if lod:
            section = (section[0], section[4], section[6])
        rings = []
        n = (6, 4, 4)[lod]
        for t, width in section:
            ring = []
            for j in range(n):
                a = s + j*tau/n
                chip = 1.+(.05 if t >= neck else .23)*cos(3*a+17*t)
                p = self.point + r*width*chip*complex(cos(a), sin(a))
                p += r*.18*t*complex(cos(s), sin(2*s))
                ring.append((p.real, self.top-self.length*t, p.imag))
            rings.append(ring)
        surface.rings(rings, section, s, r, self.length, tip_normal=-1)
        surface.cap(rings[0][::-1], 1)


def _iron(side, sign, centre):
    rng = Random(side+' bars')
    for u, v, height, reach in _IRON[side]:
        p = complex(*world(sign*(u-centre), v))
        # Attach at the underside of the steel. The narrow secondary
        # tube branches off the same small crust.
        angle = rng.random()*tau
        yield Deposit(p, height+.012, reach, .023, angle)
        q = p + .018*complex(cos(angle), sin(angle))
        yield Deposit(q, height+.007, reach*rng.uniform(.31, .75), .012, angle+2.)


# Concrete contact points and outward normals on the original broken
# faces. Outward, transverse, height, azimuth and pitch in radians.
_CHIPS = {
    'west': (
        (33.074, -.51, 5.36, -.44, -.33), (33.176, -.34, 5.42, -.39, -.26),
        (33.051, -.12, 5.16, -.25, -.79), (32.994, .09, 5.06, -.21, -.83),
        (33.104, .24, 5.13, -.21, -.83), (33.329, .37, 5.31, -.25, -.79),
        (33.405, .49, 5.39, -.26, -.33), (33.120, .67, 5.13, .54, -.75),
        (32.839, 1.07, 5.06, .48, -.65), (32.919, 1.27, 5.34, .33, -.12),
        (32.880, 1.42, 5.41, -.31, .00), (32.928, 1.57, 5.36, -.31, .00),
        (33.022, 1.88, 5.24, -.25, .12), (33.045, 2.17, 5.15, .01, -.78),
        (33.152, 2.28, 5.19, -.86, .05), (33.431, 2.46, 5.22, -.58, .05),
        (33.536, 2.65, 5.38, -.19, 0.), (33.561, 2.78, 5.35, -.19, 0.),
        (33.727, 3.36, 5.24, -.37, .06), (33.691, 3.58, 5.15, -.50, -1.22),
        (34.047, 3.74, 5.27, -.56, -.19), (34.247, 3.91, 5.45, -.72, -.34),
        (34.190, 4.16, 5.23, -.26, -.83), (34.418, 4.29, 5.39, -.53, -.39),
        (31.441, 1.335, 4.849, .0, -1.57), (31.718, 1.792, 4.844, .0, -1.57),
        (31.835, 2.095, 4.844, .0, -1.57), (31.996, 2.703, 4.857, .0, -1.57),
        (32.437, 3.614, 4.848, .0, -1.57), (32.379, 3.845, 4.825, .0, -1.57),
        (32.326, 4.245, 4.832, .0, -1.57), (29.978, 1.819, 4.771, .0, -1.57),
        (31.401, 3.590, 4.816, .0, -1.57), (31.385, 4.013, 4.776, .0, -1.57),
        (31.632, -.768, 4.880, .0, -1.57), (31.565, -.509, 4.854, .0, -1.57),
        (31.448, -.467, 4.837, .0, -1.57), (31.437, -.153, 4.817, .0, -1.57),
        (30.875, .166, 4.788, .0, -1.57), (30.653, .142, 4.781, .0, -1.57),
        (30.334, .190, 4.775, .0, -1.57), (28.553, -.411, 4.726, .0, -1.57),
        (27.153, .900, 4.726, .0, -1.57), (26.813, 1.291, 4.726, .0, -1.57),
    ),
    'east': (
        (36.938, -1.71, 5.35, 1.09, -.24), (36.417, -1.58, 5.20, .65, -1.20),
        (36.627, -1.46, 5.44, .86, -.25), (36.474, -1.36, 5.29, .83, -.17),
        (36.206, -1.25, 5.18, .24, -.91), (36.062, -1.14, 5.09, .24, -.91),
        (35.680, -.37, 5.09, .72, -1.10), (35.411, -.07, 5.22, 1.25, -.06),
        (35.063, .12, 5.07, .19, -.61), (35.077, .23, 5.12, .19, -.61),
        (35.070, .42, 5.16, .19, -.61), (35.111, .51, 5.32, .18, -.20),
        (34.980, .62, 5.08, .17, -.57), (35.326, 1.21, 5.27, -.43, -.94),
        (35.469, 1.34, 5.39, -.47, .03), (35.412, 1.56, 5.28, .40, -.96),
        (35.120, 1.67, 5.13, .39, -.84), (34.975, 2.09, 5.14, .39, -.95),
        (34.731, 2.38, 5.12, .71, -.85), (34.570, 2.56, 5.07, .46, -.78),
        (34.483, 2.812, 5.017, .0, -1.57), (34.442, 2.358, 5.021, .0, -1.57),
        (34.270, 2.186, 4.991, .0, -1.57), (34.080, 1.699, 4.931, .0, -1.57),
        (33.523, .560, 4.899, .0, -1.57), (33.335, .269, 4.886, .0, -1.57),
        (32.877, -.150, 4.854, .0, -1.57), (33.024, 1.703, 4.833, .0, -1.57),
        (32.495, .253, 4.837, .0, -1.57), (31.937, -.074, 4.800, .0, -1.57),
        (33.390, -1.355, 4.860, .0, -1.57), (33.614, -1.592, 4.868, .0, -1.57),
        (33.751, -1.692, 4.873, .0, -1.57), (33.942, -1.928, 4.855, .0, -1.57),
        (34.108, -2.550, 4.799, .0, -1.57), (34.203, -2.665, 4.788, .0, -1.57),
        (34.484, -2.794, 4.776, .0, -1.57), (32.019, -1.943, 4.776, .0, -1.57),
        (32.518, -2.613, 4.776, .0, -1.57), (32.422, -2.924, 4.776, .0, -1.57),
    ),
}


@dataclass(frozen=True)
class Flake:
    centre: complex
    height: float
    face: complex
    pitch: float
    size: float
    seed: float

    def sculpt(self, surface, lod):
        # The slab has already broken into facets. Follow the actual
        # plane of each chip, feathering the edge back into the cement.
        if self.size < (0., .105, .133)[lod]:
            return
        s, r = self.seed, self.size
        outward, vertical = cos(self.pitch), sin(self.pitch)
        section = ((-.35, .37), (-.11, 1.), (.047, .97), (.078, .74),
                   (.139, .83), (.186, .54), (.211, .15))
        # Preserve the scallops and radial subdivisions of the large
        # plates. The small scales need only the rim and the lifted tip.
        if lod == 2 or not lod and r < .042:
            section = (section[0], section[1], section[-1])
        elif lod or r < .064:
            section = (section[0], section[1], section[4], section[6])
        elif r < .105:
            section = tuple(section[i] for i in (0, 1, 2, 4, 6))
        else:
            section = tuple(section[i] for i in (0, 1, 2, 3, 4, 6))
        rings, profile = [], []
        n = (10 if r >= .105 else 7 if r >= .064 else 5, 6, 5)[lod]
        for j, (depth, width) in enumerate(section):
            ring = []
            for i in range(n):
                a = s + i*tau/n
                cut = cos(7*a+s) + .71*sin(4*a+depth)
                edge = width*r*(1.+.179*cut+.076*cos(11*a-2*s))
                across, down = edge*cos(a), edge*sin(a)*(.81+.24*sin(s))
                rise = r*(depth+.032*sin(3*a+5*width)+.016*cut)
                p = self.centre + self.face*complex(rise*outward+down*vertical, across)
                ring.append((p.real, self.height+rise*vertical-down*outward, p.imag))
            rings.append(ring)
            profile.append((j/(len(section)-1), width))
        start = len(surface.points)
        surface.rings(rings, profile, s, r*1.72, r)
        for i in range(1, n-1):
            surface.indices.extend((start, start+i+1, start+i))


def _crust(side, sign, centre):
    rng = Random(side+' leachate')
    for u, v, y, angle, pitch in _CHIPS[side]:
        p = complex(*world(sign*(u-centre), v))
        face = complex(*world(sign*cos(angle), sin(angle)))
        size = rng.uniform(.066, .147)
        yield Flake(p, y, face, pitch, size, rng.random()*tau)
        # Smaller superposed scales at the worn margins of the wettest
        # patches. Their centres overlap the plate underneath.
        for _ in range(rng.randint(1, 3)):
            q = p+face*size*complex(.043, rng.uniform(-.72, .72))
            yield Flake(q, y, face, pitch, size*rng.uniform(.25, .57), rng.random()*tau)
        if pitch < -.50:
            depth = min(rng.uniform(.08, .27), y-clearance(sign < 0, u, v)-.035)
            if depth > .06:
                yield Deposit(p, y+.018, depth, .024, rng.random()*tau)


# The soffit above the wreck rises unevenly towards the torn edge.
# Outward distance, across, slab height, half width and relief in metres.
# The heavy west tooth has a broad seat and a much drier, divided tail.
_WEST_SOAKS = (
    ((31.76, -1.02, 4.895, .044, .0), (31.632, -.768, 4.880, .213, .047),
     (31.602, -.661, 4.866, .324, .092), (31.565, -.509, 4.854, .301, .127),
     (31.448, -.467, 4.837, .402, .164), (31.419, -.291, 4.825, .360, .119),
     (31.298, -.138, 4.811, .304, .134), (31.164, -.117, 4.805, .336, .083),
     (31.082, .046, 4.798, .277, .071), (30.875, .166, 4.788, .171, .038),
     (30.653, .142, 4.781, .135, .047), (30.532, .204, 4.778, .073, .021),
     (30.334, .190, 4.775, .035, .0)),
    ((31.611, -.351, 4.860, .043, .0), (31.437, -.153, 4.817, .172, .065),
     (31.421, .022, 4.816, .202, .097), (31.278, .131, 4.806, .131, .053),
     (31.212, .262, 4.799, .073, .042), (31.241, .348, 4.800, .051, .012),
     (31.140, .504, 4.799, .021, .0)),
    # One thread follows the high crack back towards the darker room.
    ((30.749, .103, 4.785, .032, .0), (30.578, .208, 4.780, .105, .042),
     (30.411, .224, 4.776, .074, .029), (30.303, .336, 4.770, .038, .017),
     (30.108, .433, 4.766, .085, .027), (29.974, .419, 4.759, .049, .022),
     (29.857, .368, 4.754, .031, .012), (29.682, .401, 4.751, .038, .016),
     (29.544, .507, 4.748, .022, .0)),
    # The return splits on the transverse joint. Leave an open lane
    # of bare concrete between the two fans.
    ((28.917, .943, 4.735, .022, .0), (29.082, 1.012, 4.742, .067, .029),
     (29.136, 1.092, 4.746, .122, .036), (29.303, 1.107, 4.752, .194, .083),
     (29.462, 1.244, 4.756, .160, .064), (29.602, 1.276, 4.762, .239, .095),
     (29.739, 1.466, 4.765, .223, .108), (29.826, 1.663, 4.767, .273, .075),
     (29.978, 1.819, 4.771, .180, .084), (30.208, 1.942, 4.779, .096, .039),
     (30.331, 2.118, 4.788, .033, .0)),
    ((29.610, 1.353, 4.761, .027, .0), (29.880, 1.388, 4.768, .125, .049),
     (30.180, 1.312, 4.777, .062, .021), (30.364, 1.330, 4.782, .082, .035),
     (30.517, 1.259, 4.790, .041, .013), (30.683, 1.144, 4.793, .021, .0)),
    # A shorter wash curls along the daylight side of the scallops.
    ((31.203, 1.107, 4.815, .04, .0), (31.441, 1.335, 4.849, .166, .058),
     (31.561, 1.554, 4.850, .208, .117), (31.718, 1.792, 4.844, .317, .137),
     (31.817, 1.930, 4.845, .251, .084), (31.835, 2.095, 4.844, .277, .111),
     (31.968, 2.274, 4.852, .202, .058), (31.909, 2.486, 4.848, .179, .062),
     (31.996, 2.703, 4.857, .129, .039), (32.159, 2.953, 4.861, .051, .0)),
)


@dataclass(frozen=True)
class Wash:
    path: tuple[tuple[complex, float, float, float], ...]
    phase: float

    def sculpt(self, surface, lod):
        # Feed a low central rib and two smaller spill edges. The flutes
        # spread with the flow. Their shoulders weather away independently.
        if lod and max(w for _, _, w, _ in self.path) < (.0, .13, .29)[lod]:
            return
        profile = ((-1., 0.), (-.81, .39), (-.64, .70), (-.47, .41),
                   (-.28, .83), (-.12, .58), (.08, 1.), (.34, .52),
                   (.52, .69), (.77, .35), (1., 0.))
        if lod:
            profile = tuple(profile[i] for i in ((0, 2, 3, 6, 7, 8, 10) if lod == 1
                                                 else (0, 2, 6, 8, 10)))
        # A fixed cross-axis prevents the wide edges folding over each
        # other at a bend. All four borders turn back into the concrete.
        axis = self.path[-1][0]-self.path[0][0]
        across = -1j*axis/abs(axis)
        rows = []
        distance = 0.
        for i, (p, h, width, depth) in enumerate(self.path):
            if i:
                distance += abs(p-self.path[i-1][0])
            row = []
            for u, weight in profile:
                cut = self.phase + 13*distance + 4*u
                offset = width*(u + .106*sin(cut)*(1.-u*u))
                q = p+across*offset
                buried = .026+.11*width
                rib = weight*(.90+.10*cos(cut)+.12*sin(2.7*cut+5*u))
                y = h+buried-(depth+buried)*rib if depth else h+buried
                uv = (offset/.95+.23*self.phase, distance/.95)
                row.append(((q.real, y, q.imag), uv))
            rows.append(row)
        surface.sheet(rows)


def _west_soffit(centre):
    for i, strip in enumerate(_WEST_SOAKS):
        path = tuple((complex(*world(centre-u, v)), y, width, depth)
                     for u, v, y, width, depth in strip)
        yield Wash(path, 1.68*i+.71)
    # Thin remnants on the low side of the wash. Their roots are in
    # the slab so the longest straws survive even when a rib drops out.
    for u, v, y, reach, width, phase in (
            (31.435, -.149, 4.817, .211, .021, 1.4),
            (31.390, -.116, 4.814, .138, .017, 4.1),
            (30.869, .166, 4.788, .092, .014, 3.2),
            (30.653, .142, 4.781, .157, .018, 2.8),
            (30.615, .176, 4.780, .072, .011, .7),
            (29.954, 1.817, 4.771, .193, .023, 5.2),
            (29.994, 1.813, 4.772, .127, .013, 2.4),
            (31.442, 1.338, 4.849, .134, .018, .8),
            (31.729, 1.788, 4.844, .256, .025, 3.9),
            (31.762, 1.836, 4.845, .184, .018, 5.4),
            (31.840, 2.096, 4.844, .158, .016, 1.3)):
        yield Deposit(complex(*world(centre-u, v)), y+.033, reach+.033, width, phase)


# The longer teeth occupy the dry intervals between pockets in relief.tracks.
# Point on the surveyed soffit, bearing along the cleavage in outward/across
# coordinates, half span, drop, lateral sweep in half spans, surviving tip.
# Leave the outer bay of broken reinforcement open to the sky on both ramps.
_BLADES = {
    'west': (
        # A long back-swept blade with a chipped heel and two younger fins
        # on the old diagonal, before the first wet crossing.
        (30.26+.17j, .71, .208, .89, -.54, .047),
        (30.10+.04j, .59, .119, .48, -.68, .25),
        (30.37+.24j, .94, .106, .57, .41, .083),
        (30.17-.01j, .48, .091, .31, .23, .36),
        # The little cross fault faces the wreck. A missing section opens
        # a triangular window between the paired cutting edges.
        (31.22+1.40j, .43, .188, .74, -.72, .065),
        (31.38+1.46j, .25, .143, .39, .03, .41),
        (31.57+1.54j, .56, .139, .53, .58, .086),
        # Two remnants of an older ridge over the inside lane.
        (30.22+1.13j, .07, .177, .57, .46, .33),
        (30.00+1.10j, .23, .095, .46, -.28, .073),
        # A receding row on the high shoulder, below the turn of the hem.
        (30.63+3.18j, -.97, .175, .71, .48, .059),
        (30.53+3.36j, -1.12, .122, .38, -.40, .18),
        (30.76+3.07j, -.67, .105, .52, .81, .077),
    ),
    'east': (
        # The fan under the sand-side fork spreads into the open mouth.
        (31.48-1.79j, .56, .223, .96, .44, .054),
        (31.25-1.92j, .68, .138, .64, -.32, .109),
        (31.60-1.70j, .39, .147, .46, .83, .31),
        (31.35-1.77j, .86, .087, .35, -.76, .25),
        # The wide blade at the return has lost its point. A pair of
        # narrow lamellae now hang past it on the far side of the break.
        (32.75-1.25j, 1.48, .204, .45, -.23, .42),
        (32.70-1.07j, 1.81, .141, .77, .35, .074),
        (32.83-1.16j, 1.26, .088, .63, .17, .093),
        # Cut back the profile towards daylight, clear of the bent rods.
        (33.39-.16j, .67, .177, .56, -.62, .076),
        (33.56-.05j, .48, .099, .32, .63, .22),
        # Off-axis growth above the steepest sand. A short splinter
        # shares its root with the blade facing down the ramp.
        (32.44-2.69j, 1.23, .193, .51, .42, .067),
        (32.40-2.85j, 1.44, .107, .32, -.51, .36),
        (32.51-2.45j, 1.51, .125, .37, .71, .12),
    ),
}


@dataclass(frozen=True)
class Blade:
    roof: relief.Soffit
    point: complex
    bearing: float
    span: float
    drop: float
    sweep: float
    break_width: float

    def sculpt(self, surface, lod):
        if self.span < (0., .114, .168)[lod]:
            return
        west = self.roof.origin < 0
        sign = -1 if west else 1
        p, w = self.point, self.span
        s = 7*p.real+11*p.imag
        axis = complex(cos(self.bearing), sin(self.bearing))
        # Keep the whole taper above the rising sand. Use the same
        # surveyed footprint at all distances, including the swept tip.
        top = self.roof.height(p)+.053
        floor = max(clearance(west, q.real, q.imag)
                    for q in (p, p+w, p-w, p+1j*w, p-1j*w))
        length = min(self.drop+.053, top-floor-.055)
        if length < .175:
            return
        # A projecting keel, a re-entrant groove beside it and two worn
        # flanks. Twist the cleavage slightly from the heel to the tip.
        outline = (1.+.04j, .29+.98j, -.11+.44j, -.57+.74j, -1.+.01j,
                   -.65-.51j, -.25-.94j, .22-.48j, .63-.54j)
        cut = self.break_width
        profile = ((0., 1.29), (.19, 1.), (.34, .82), (.52, .72),
                   (.71, .39+.44*cut), (.93, .097+.92*cut), (1., cut))
        if lod:
            outline = tuple(outline[k] for k in ((0, 1, 3, 4, 6, 8) if lod == 1
                                                  else (0, 1, 4, 6)))
            profile = tuple(profile[k] for k in ((0, 1, 3, 4, 6) if lod == 1 else (0, 3, 6)))
        rings = []
        for t, size in profile:
            twist = t*(.19*sin(s)+.087*cos(5*t+s))
            tangent = axis*complex(cos(twist), sin(twist))
            drift = self.sweep*t*(1.68-.68*t)
            centre = p+w*axis*complex(drift, .12*t*sin(s+3*t))
            ring = []
            for corner in outline:
                # Polished facets run unbroken into the narrower lower
                # blade. The worn step on the broad face dies out first.
                wear = .094*cos(s+5*corner.real+2*corner.imag+4*t)
                shoulder = .13*sin(9*t+s+3*corner.imag)*(1.-t)
                scale = w*size*(1.+wear+shoulder)
                thick = .37+.11*sin(s)+.09*t
                q = centre+tangent*scale*complex(corner.real, sign*thick*corner.imag)
                root = (self.roof.height(q)+.053-top)*(1.-t)**3
                chip = cut*w*(.41+.36*corner.real+.12*corner.imag)*t**4
                y = top+root-length*t+chip
                local = self.roof.local(q)
                ring.append((local.real, y, local.imag))
            rings.append(ring)
        layout = surface.stone_uv(rings, s, .56)
        surface.rings(rings, profile, s, w, length, balance_faces=True,
                      profile_uv=layout, tip_normal=-1)


def groups():
    for side, sign, centre in (('west', -1, 31.), ('east', 1, 33.)):
        rng = Random('limestone_' + side)
        shapes = []
        west = sign < 0
        # Soda straws collect at two or three breaks per sheet. Where
        # there is no undercut the drapery runs uninterrupted between them.
        for sheet in drapes(west):
            shapes.append(sheet)
            for _ in range(rng.randint(2, 4)):
                split = rng.uniform(.14, .86)
                for j in range(rng.randint(6, 15)):
                    t = split+rng.uniform(-.098, .098)
                    (q, top), = sheet.section(t, ((.087, .50),))
                    (_, end), = sheet.section(t, ((0., 1.),))
                    u, v = centre+sign*(q.real*C-q.imag*S), q.real*S+q.imag*C
                    h = rng.uniform(.045, .37) if j else rng.uniform(.38, .77)
                    foot = max(3., end-h)
                    if (-.65 < v < 4.9 if west else -2.6 < v < 2.91):
                        foot = max(foot, clearance(west, u, v)+.033)
                    if top-foot < .157:
                        continue
                    width = rng.uniform(.017, .077) if j else rng.uniform(.085, .137)
                    shapes.append(Fold((q.real, q.imag), max(top+.124, sheet.height), foot,
                                       width, width*.60, rng.random()*tau, rng.random()*tau))

        shapes.extend(_iron(side, sign, centre))
        shapes.extend(_crust(side, sign, centre))
        # On the broken face the new deposits cross the base of the
        # rusty reinforcement. Keep the bent outer ends bare.
        for face, samples in _CASTS[side]:
            direction = complex(*world(sign*face.real, face.imag))/abs(face)
            path = [(complex(*world(sign*(u-centre), v)), y, w) for u, v, y, w in samples]
            shapes.append(Cast(direction, tuple(path), rng.random()*tau))
        for knots in _JOINTS[side]:
            path = []
            for u, v, w in knots:
                p = complex(*world(sign*(u-centre), v))
                y = 4.726 if west else 4.752+.009*(u-29.)
                path.append((p, y, w))
            shapes.append(Joint(tuple(path), rng.random()*tau))
        if west:
            shapes.extend(_west_soffit(centre))
        for vein in relief.veins(west):
            shapes.append(vein)
            for p, top, end, radius, phase in relief.points(vein):
                u, v = centre+sign*(p.real*C-p.imag*S), p.real*S+p.imag*C
                end = max(end, clearance(west, u, v)+.036)
                if top-end > .094:
                    shapes.append(Fold((p.real, p.imag), top, end, radius, .78*radius,
                                       phase+.53, phase))
        roof = relief.WEST if west else relief.EAST
        shapes.extend(Blade(roof, *spec) for spec in _BLADES[side])
        yield 'lip_'+side, *world(sign*centre, 0.), shapes


def grow(surface, shape, lod):
    if isinstance(shape, Curtain):
        shape.grow(surface, lod)
        return
    if isinstance(shape, (Blade, Flake, Cast, Joint, Deposit, Wash, relief.Vein)):
        shape.sculpt(surface, lod)
        return
    r = shape.span
    if r < (0., .088, .118)[lod]:
        return
    n = (10 if r >= .105 else 8 if r >= .072 else 5 if r >= .037 else 4, 7, 5)[lod]
    x, z = shape.centre
    ca, sa = cos(shape.bearing), sin(shape.bearing)
    phase = shape.phase
    height = shape.top-shape.foot
    # A straw has a hollow bore. If the end has broken off, expose
    # more of the older growth around it and a scalloped fracture.
    broken = cos(phase*2.7) > .27
    neck = .48 + .108*sin(phase)
    bore = (.33 if broken else .136)+.049*cos(1.37*phase)
    bevel = min(.034, r*.15/height)
    profile = ((0., .94), (.165, 1.03), (.325, .77), (neck, .62), (neck+.056, .685),
               (neck+.119, .48), (.763, .35+.26*bore), (.853, bore*1.12),
               (.943, bore), (1.-bevel, bore*1.17), (1., bore*.946),
               (1.-.33*bevel, bore*(.51 if broken else .64)), (1.-2.4*bevel, bore*.47))
    if lod:
        profile = tuple(profile[i] for i in ((0, 2, 4, 6, 8, 10) if lod == 1 else (0, 4, 8, 10)))
    elif r < .037:
        # Fine straws have a solid end. The middle of the long narrow
        # neck below the shoulder has no visible change of curvature.
        profile = tuple(profile[i] for i in (0, 2, 5, 10))
    elif r < .072:
        # Keep the rolled lip, the eccentric break and the dark bore.
        keep = (0, 2, 4, 7, 9, 10, 11, 12) if broken else (0, 2, 4, 7, 9, 10, 12)
        profile = tuple(profile[i] for i in keep)
    else:
        # The older, larger teeth still have a second shoulder under
        # the fracture and a separate back wall inside the chipped rim.
        profile = tuple(profile[i] for i in (0, 2, 4, 5, 6, 8, 9, 10, 11, 12))
    rings = []
    for t, size in profile:
        ring = []
        for j in range(n):
            angle = tau*j/n
            rib = .165*sin(4*angle+phase+.36*t)+.105*cos(3*angle-phase)
            d = size*(1+rib*(1.-.66*t))*(1+.073*sin(13*t+phase+angle))
            u = r*(cos(angle)*d+.23*min(t, .84)*sin(phase))
            v = r*((shape.depth/r+(.86-shape.depth/r)*t)*sin(angle)*d
                   +.13*sin(3*min(.84,t)+phase)*min(.84,t))
            chip = (.56+.34*sin(angle+phase)+.1*cos(3*angle)) if broken else .13
            tip = bevel*chip*t**6
            ring.append((x+u*ca-v*sa, shape.top-(t-tip)*height, z+u*sa+v*ca))
        rings.append(ring)
    # Both sides of the broken rim are visible from the street.
    layout = surface.stone_uv(rings, phase, .53)
    if not lod and r < .037 and not broken:
        surface.spire(rings, profile, phase, r, height, -1, layout)
    else:
        surface.rings(rings, profile, phase, r, height, tip_normal=-1, profile_uv=layout)
    surface.cap(rings[0][::-1], 1)


def check_position(group, x, y, z):
    x, z = x+group.x, z+group.z
    u, v = abs(x*C-z*S), x*S+z*C
    west = group.name == 'lip_west'
    assert 25.5 < u < 40. and -4.5 < v < 6.7 and 2.9 < y < 5.82, (group.name, u, y, v)
    left, right = (-.43, 4.65) if west else (-2.32, 2.67)
    if left < v < right:
        assert y >= clearance(west, u, v)-.18, (group.name, u, y, v)
