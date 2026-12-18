"""East retaining wall. The old waterline broke in two above the striped kerb."""
from dataclasses import dataclass
from math import ceil, cos, dist, pi, sin, tau

import skirt
from lamina import seam
from walls import SEAMS

HOST = SEAMS['seam_ramp'][0]
GROUP = 'organ_gate'
SLAB = 4.753


def track(knots, spacing):
    """Walk a section without losing a surveyed change of grade."""
    yield knots[0]
    for a, b in zip(knots, knots[1:]):
        n = max(1, ceil(dist(a[:2], b[:2])/spacing))
        for i in range(1, n+1):
            yield tuple(p+(q-p)*i/n for p, q in zip(a, b, strict=True))


def reveal(u, y, depth):
    # The sand rises into the southern end. Don't let a cornice expand
    # at shoulder height. Two hanger straps and a duct come through the
    # wall near the slab. Roll the stone back inside the steel there.
    ankle = max(2.73, skirt.bed(max(-3., min(7.68, u)), 0.)+1.93)
    allowed = .269 + .94*max(0., y-ankle)
    if u < -.42:
        allowed = min(allowed, .398)
    if y > 4.04:
        for lo, hi, stop in ((-.96, -.74, .19), (5.39, 6.56, .055), (6.84, 7.07, .31)):
            allowed = min(allowed, stop+2.35*max(lo-u, 0., u-hi))
    if depth <= allowed-.053:
        return depth
    # Compress the relief gradually as the sand rises. A hard clamp
    # would flatten all the ridges into the same shiny face.
    return allowed-.053/(1.+(depth-allowed+.053)/.053)


@dataclass(frozen=True)
class Ridge:
    seed: float
    # A broken lower edge. Each station is (along, elevation, projection).
    edge: tuple

    def grow(self, mesh, wall, lod):
        # The heavy necks underneath the slab part above the pale shelf.
        # Leave vertical windows all the way through to the cold concrete.
        section = ((0., .86), (.064, .95), (.128, .82), (.246, .91),
                   (.37, .82), (.43, .63), (.55, .66), (.73, .44),
                   (.84, .39), (.917, .22), (.958, .25), (1., 0.))
        if lod:
            section = tuple(section[i] for i in ((0, 1, 3, 5, 6, 8, 10, 11)
                                                 if lod == 1 else (0, 3, 6, 8, 11)))
        contour = list(track(self.edge, (.075, .14, .26)[lod]))
        rows = []
        for t, gauge in section:
            row = []
            for u, foot, reach in reversed(contour):
                edge = min(1., (u-contour[0][0])/.29, (contour[-1][0]-u)/.33)
                phase = 7*u+self.seed+.53*sin(3.1*u+4.4*t)
                core = .5+.5*cos(phase)
                chip = max(0., cos(2.2*phase-.69*t))**6
                lobe = .5+.5*cos(17*u+1.3*sin(phase)+1.4*t)
                notch = (.49*chip + .23*max(0., cos(31*u+2*t))**4)*edge
                v = -.041 + reach*edge*gauge*(.64+.47*core+.21*lobe**2-notch)
                x = u+.101*sin(1.7*u+4*t+self.seed)*sin(pi*t)*edge
                y = SLAB-t*(SLAB-foot)+t*(.092*chip-.071*lobe+.031*sin(11*u+3*t))
                row.append(wall.point(x, y, v))
            rows.append(row)
        # One continuous mineral island across each eroded buttress.
        mesh.sheet(chart(rows, .92, self.seed, 0))


RIDGES = (
    Ridge(1.07, ((-2.78, 4.39, .14), (-2.03, 3.91, .39), (-1.71, 3.21, .46),
                 (-1.25, 3.57, .33), (-.94, 4.24, .24))),
    Ridge(4.44, ((-.62, 4.26, .24), (-.32, 3.38, .32), (.18, 2.89, .41),
                 (.72, 3.12, .74), (1.09, 3.58, .48), (1.59, 3.83, .91), (1.87, 4.33, .6))),
    # A missing wedge above the old waterline leaves the concrete visible
    # between two offset ribs. Keep the thin, chipped heel on the high side.
    Ridge(3.18, ((1.52, 4.58, .35), (1.88, 3.76, .64), (2.08, 3.53, .72),
                 (2.22, 3.93, .48), (2.39, 4.08, .37), (2.48, 4.31, .28),
                 (2.66, 4.22, .39), (2.83, 4.45, .22), (3.06, 4.07, .42),
                 (3.12, 3.62, .32), (3.3, 2.71, .55), (3.48, 3.42, .83),
                 (3.83, 3.61, .38), (4.11, 4.38, .82))),
    Ridge(5.96, ((3.72, 4.24, .57), (3.96, 3.26, .62), (4.19, 2.47, .83),
                 (4.57, 2.38, .79), (4.91, 2.63, .51), (5.17, 3.21, .56),
                 (5.52, 3.44, .48), (5.66, 4.31, .23))),
    Ridge(2.27, ((6.09, 4.16, .17), (6.31, 3.63, .46), (6.56, 2.92, .57),
                 (6.82, 2.61, .63), (7.12, 2.87, .37), (7.47, 3.27, .61), (7.68, 4.41, .47))),
)


@dataclass(frozen=True)
class Shelf:
    seed: float
    scale: float
    course: tuple
    # Local intervals of exposed amber in the re-entrant face.
    windows: tuple = ()

    def sections(self, wall, lod):
        # Old dry crest and a darker return. These are complementary parts
        # of a single cut. They share the sharp crest, including its UVs.
        profile = ((1., 0.), (.81, .46), (.56, .59), (.39, .85), (.18, .92),
                   (.09, .83), (0., 1.), (-.11, .97), (-.24, .73),
                   (-.28, .52), (-.43, .62), (-.71, .35), (-1., 0.))
        keep = (range(13), (0, 2, 4, 6, 7, 9, 10, 12), (0, 3, 6, 9, 12))[lod]
        course = list(track(self.course, (.053, .121, .225)[lod]))
        rows = []
        for k in keep:
            h, weight = profile[k]
            row = []
            for u, level, reach in reversed(course):
                edge = min(1., (u-course[0][0])/.22, (course[-1][0]-u)/.19)
                s = 5.7*u+self.seed
                flute = .5+.5*cos(17.2*u+.83*cos(s)+.8*h)
                scar = max(0., cos(10*u-1.6*sin(s)+.41*h))**6
                gauge = self.scale*(.83+.18*sin(s)+.14*flute)*(.62+.38*edge)
                v = -.034+weight*reach*edge*(1.+.14*flute-.31*scar+.08*sin(41*u+h))
                y = level+gauge*h+.044*sin(s)+.046*scar-.059*flute+.017*sin(32*u)
                row.append(wall.point(u, y, v))
            rows.append(row)
        return rows, keep.index(6)

    def glints(self, mesh, wall, lod):
        if not self.windows:
            return
        rows, lip = self.sections(wall, lod)
        for a, b in self.windows:
            trace = []
            for x, y, z in rows[lip]:
                p = complex(x, z)
                u = ((p-wall.start)/wall.along).real
                if a <= u <= b:
                    trace.append((p, y))
            if len(trace) >= 3:
                # The taper is barely 2 mm in radius at its tips. Let
                # both ends dive below the shared crest before it breaks.
                exposed = [(p+wall.along*1j*(.009*sin(pi*i/(len(trace)-1))-.004), y)
                           for i, (p, y) in enumerate(trace)]
                seam(mesh, exposed, .016, self.seed)


# The old high water mark broke near the middle. One end falls towards
# the amber pocket, the other turns uphill and is mostly buried in sand.
SHELVES = (
    Shelf(4.05, .196, ((-2.48, 3.92, .19), (-1.97, 3.79, .29), (-1.61, 3.33, .28),
                       (-1.21, 3.29, .22), (-1.05, 3.06, .18))),
    Shelf(1.02, .153, ((-.38, 3.18, .21), (.03, 2.94, .36), (.65, 2.89, .46),
                       (.88, 2.79, .36), (1.27, 2.92, .41), (1.61, 2.82, .29))),
    Shelf(3.92, .227, ((.72, 3.92, .47), (1.12, 3.71, .68), (1.48, 3.74, .82),
                       (1.84, 3.57, .65), (2.07, 3.69, .58), (2.19, 3.57, .39),
                       (2.31, 3.64, .18))),
    Shelf(5.61, .247, ((1.46, 3.61, .24), (1.81, 3.31, .47), (2.12, 3.12, .61),
                       (2.49, 3.15, .55), (2.88, 2.86, .51), (3.11, 2.91, .44),
                       (3.34, 2.72, .33)), ((2.34, 2.66),)),
    Shelf(2.18, .287, ((3.39, 2.95, .19), (3.68, 2.61, .37), (3.95, 2.65, .25),
                       (4.21, 2.48, .34), (4.66, 2.45, .32), (4.96, 2.34, .27), (5.23, 2.4, .14)),
          ((3.66, 3.89), (4.36, 4.73))),
    Shelf(.27, .167, ((6.12, 3.14, .22), (6.49, 2.77, .39), (6.93, 2.59, .25),
                      (7.23, 2.78, .35), (7.51, 2.85, .24))),
)


@dataclass(frozen=True)
class Blade:
    """A rib of calcite exposed when a patch of the wall broke away."""
    u: float
    depth: float
    foot: float
    radius: float
    drift: float
    seed: float

    def sculpt(self, mesh, wall, lod, *, root=SLAB):
        r, s = self.radius, self.seed
        # A scalloped waist and a final flared bead break up the taper.
        knot = .33+.061*sin(2*s)
        section = ((0., 1.24), (.126, .92), (.216, .69), (knot, .55),
                   (knot+.041, .63), (.59, .39), (.704, .32), (.83, .16),
                   (.92, .103), (.962, .123), (1., .012))
        sides = 12 if r > .166 else 8
        if lod == 2:
            section = tuple(section[i] for i in (0, 4, 6, 10))
            sides = 4
        elif lod == 1 or r < .09:
            section = tuple(section[i] for i in (0, 2, 4, 5, 7, 10))
            sides = 6 if r > .089 else 5
        elif r < .14:
            section = tuple(section[i] for i in (0, 1, 3, 4, 5, 7, 8, 10))
        rows = []
        for t, size in section:
            row = []
            turn = self.drift*(1.-(1.-t)**2)+r*.19*sin(s+5*t)*sin(t*pi)
            # Lean back against the wall below the heavy collar. The
            # eaves grow out toward the aisle, the younger tips hang plumb.
            reach = self.depth*(.82+.24*sin(t*pi)-.34*t*t)
            for i in range(sides):
                a = tau*i/sides+s
                barb = max(0., cos(3*a-.7*t+s))**3
                scale = r*size*(.84+.4*barb+.15*sin(5*a+2*t))
                u = self.u+turn+scale*cos(a)
                v = reach+scale*(.48+.38*t)*sin(a)
                y = root-(root-self.foot)*(t+.064*sin(pi*t)*cos(a+s))
                row.append(wall.point(u, y, v))
            rows.append(row)
        mesh.spire(rows, section, s, r, root-self.foot, -1, mesh.stone_uv(rows, s, .73))


# Clusters have different weights and directions. A dark open throat
# separates the long horns on the uphill side from the downward cascade.
TEETH = (
    Blade(-1.88, .18, 3.50, .157, .08, 1.49),
    Blade(-1.69, .21, 3.08, .119, -.022, 5.53),
    Blade(-.34, .18, 3.25, .099, .11, 3.98),
    Blade(.32, .276, 2.58, .198, .17, .79),
    Blade(.66, .301, 2.42, .122, .06, 3.11),
    Blade(.82, .419, 3.27, .165, -.046, 5.52),
    Blade(1.37, .711, 3.01, .138, .19, 3.33),
    Blade(1.85, .72, 2.52, .258, .22, 5.37),
    Blade(2.22, .516, 3.38, .116, -.03, 1.32),
    Blade(2.78, .236, 3.99, .072, .06, .77),
    Blade(3.21, .53, 2.52, .18, -.07, 2.29),
    Blade(3.99, .65, 2.31, .224, -.098, 4.77),
    Blade(4.21, .485, 1.91, .147, -.054, 3.96),
    Blade(4.57, .39, 2.003, .099, .005, 2.14),
    Blade(4.96, .422, 2.36, .112, -.093, 3.28),
    Blade(6.76, .33, 2.34, .185, -.04, 5.52),
    Blade(7.18, .28, 2.12, .13, .07, 1.36),
)


# Water ran through fractures behind the ledges. The low ends meet
# the white splays measured down at the painted kerb and the high bank.
TRACES = (
    ((-1.82, 3.74, .087), (-1.61, 3.32, .143), (-1.68, 3.09, .088), (-1.58, 2.87, .04)),
    ((2.83, 3.08, .18), (3.15, 2.79, .224), (3.02, 2.61, .184), (3.18, 2.38, .122),
     (3.33, 2.27, .088), (3.28, 2.07, .117), (3.14, 1.98, .139), (3.18, 1.54, .073)),
    ((6.72, 2.93, .12), (6.98, 2.66, .158), (6.92, 2.49, .136), (6.81, 2.11, .13),
     (6.87, 2.02, .113), (6.97, 1.66, .122), (6.91, 1.51, .083), (6.92, 1.24, .061)),
)


def stream(mesh, wall, route, lod):
    profile = ((1., 0.), (.72, .74), (.57, .54), (.39, 1.), (.21, .9),
               (-.13, .58), (-.33, .77), (-.58, .95), (-.77, .31), (-1., 0.))
    if lod:
        profile = tuple(profile[i] for i in (0, 3, 5, 7, 9))
    rows = []
    for u, y, r in track(route, (.059, .122, .19)[lod]):
        row = []
        for w, v in profile:
            x = u+1.65*w*r*(1.+.21*sin(15*y+w))
            depth = -.022+v*r*(1.17+.19*cos(18*y+3*w))
            row.append(wall.point(x, y, depth))
        rows.append(row)
    mesh.sheet(chart(rows, .64, route[0][0], 0))


def chart(rows, tile, seed, lip):
    """Wrap one chart over a cut, keeping bedding parallel to its crest."""
    arc = [0.]
    for a, b in zip(rows[lip], rows[lip][1:]):
        arc.append(arc[-1]+dist(a, b)/tile)
    u = [l-.5*arc[-1]+.36*cos(seed) for l in arc]
    fall = [[0.]*len(u)]
    for a, b in zip(rows, rows[1:]):
        fall.append([s+dist(p, q)/tile for s, p, q in zip(fall[-1], a, b, strict=True)])
    charted = []
    for row, v in zip(rows, fall, strict=True):
        charted.append([(p, (x, y-offset+.39*sin(seed)))
                        for p, x, y, offset in zip(row, u, v, fall[lip], strict=True)])
    return charted


@dataclass(frozen=True)
class Wall:
    start: complex
    along: complex = HOST.along

    def point(self, u, y, v):
        p = self.start+self.along*complex(u, reveal(u, y, v))
        return p.real, y, p.imag

    def grow(self, mesh, lod):
        for back in RIDGES:
            back.grow(mesh, self, lod)
        for rib in TEETH:
            rib.sculpt(mesh, self, lod)
        if lod:
            return
        # The smallest spikes leave the underside of an existing ledge.
        # Take their roots from actual vertices on its rolled edge.
        for shelf in SHELVES:
            rows, lip = shelf.sections(self, lod)
            for i, (x, y, z) in enumerate(rows[lip][3:-3], 3):
                local = (complex(x, z)-self.start)/self.along
                u, v = local.real, local.imag
                if v < .137 or cos(9*u+shelf.seed)+.67*sin(19*u) < .24:
                    continue
                r = .024+.017*(1.+sin(29*u))
                fall = r*(5.6+3.1*cos(48*u+shelf.seed))
                top = y+.048
                Blade(u, v-.034, top-fall, r, .041*cos(i), i+.77).sculpt(mesh, self, lod, root=top)

    def contact(self, mesh):
        # The main ribs, rolled returns and old ledges stop shots. Loose
        # flakes at the ebb line have the underlying concrete for support.
        self.grow(mesh, 1)
        for shelf in SHELVES:
            rows, _ = shelf.sections(self, 1)
            mesh.sheet(chart(rows, .86, shelf.seed, 0))

    def chalk(self, mesh, lod):
        for shelf in SHELVES:
            rows, lip = shelf.sections(self, lod)
            mesh.sheet(chart(rows, .86, shelf.seed, lip)[:lip+1])
        skirt.toe(mesh, lod, self.start, self.along)

    def sinter(self, mesh, lod):
        for shelf in SHELVES:
            rows, lip = shelf.sections(self, lod)
            mesh.sheet(chart(rows, .86, shelf.seed, lip)[lip:])
        for route in TRACES:
            stream(mesh, self, route, lod)


@dataclass(frozen=True)
class Amber:
    wall: Wall

    def grow(self, mesh, lod):
        for shelf in SHELVES:
            shelf.glints(mesh, self.wall, lod)
