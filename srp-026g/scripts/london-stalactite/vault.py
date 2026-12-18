"""Overlapping limestone benches along the garage beams, measured in metres."""
from dataclasses import dataclass, replace
from math import ceil, cos, dist, exp, pi, sin, tau
from random import Random

import canopy
import lift
from garage import BAYS, C, S, world


# Each run is a chain of overlapping overhangs. Wide intervals cross the
# aisles, narrower ones fold round the concrete lift wells and the sand.
# Points are in the basis of the ducts. The width is the half-width at crest.
_RUNS = {
    'mouth': (
        (1.66, -28+1j, -24+2j, -19+1j, -16-2j),
        (1.34, -28-1j, -22-1.6j, -16-2j),
        (1.49, -25+2j, -23+5j, -19+7j)),
    'elbow': (
        (1.81, -20+4j, -16+1j, -15-3j, -10-3j),
        (1.73, -20-3j, -15-5j, -9-6j),
        (1.58, -16+2j, -12+4j, -7+3j),
        (1.45, -14-2j, -13+3j, -14+8j)),
    'shaft': (
        (1.62, -10-2j, -6-4j, -1-2j, 3-1j),
        (1.34, -8-6j, -3-5j, 3-6j, 8-7j),
        (1.82, -6+4j, -1+3j, 3+2j, 6-2j),
        (1.39, -7+3j, -6-2j),
        (1.46, -3+3j, -2-2j, 1-5j)),
    'cornice': (
        (1.63, -21+6j, -17+9j, -12+11j, -7+12j),
        (1.47, -20+9j, -16+11j, -11+12j),
        (1.6, -16+9j, -12+6j, -7+5j),
        (1.31, -10+11j, -7+7j)),
    'return': (
        (1.72, -8+11j, -4+10j, 2+9j, 6+8j),
        (1.56, -6+5j, -3+8j, 1+7j, 4+4j),
        (1.62, 1+9j, 3+5j, 7+4j),
        (1.44, 5+8j, 9+9j, 13+7j, 17+4j)),
    'pillar': (
        (1.78, 4+3j, 9+5j, 14+3j, 18+2j),
        (1.56, 5+9j, 9+5j, 11+1j, 16-.5j),
        (1.44, 8+8j, 12+6j, 13+2j),
        (1.86, 5-2j, 10+0j, 10+5j)),
    'throat': (
        (1.84, 3-7j, 8-6j, 12-5j, 16-6j),
        (1.71, 4+1j, 6-4j, 9-7j, 13-9j),
        (1.57, 8-8j, 10-4j, 14-1j),
        (1.58, 12-6j, 14-2j, 18+0j)),
    'east': (
        (1.75, 15-6j, 19-4j, 21+0j, 26+1j),
        (1.56, 16+3j, 20+1j, 24-1j, 28-2j),
        (1.31, 25+1j, 28+0j),
        (1.42, 17-5j, 21-2j)),
    'fall': (
        (1.68, -14-5j, -10-8j, -9-12j, -5-14j),
        (1.45, -8-4j, -8-9j, -5-13j),
        (1.56, -9-14j, -4-15j, 1-14j, 4-15j)),
    'bank': (
        (1.55, 1-15j, 6-13j, 11-12j, 15-9j, 18-6j),
        (1.72, 2-13j, 6-9j, 9-5j),
        (1.61, 8-14j, 9-10j, 13-7j),
        (1.54, 4-13j, 3-8j, 5-5j)),
}


# The water no longer follows every joint. Leave the old path knots in
# the survey above, so removing one pour does not shift the origin or
# re-roll the adjacent ledges. Both the shell and its teeth are absent.
_DRY = {
    (-14-2j, -13+3j),                          # beyond the west turn
    (-16+11j, -11+12j), (-10+11j, -7+7j),       # north cross aisle
    (-3+8j, 1+7j), (9+9j, 13+7j),              # return over the crates
    (9+5j, 14+3j), (8+8j, 12+6j),              # high side of the pillar
    (8-8j, 10-4j), (12-6j, 14-2j),             # opening above the crossing
    (2-13j, 6-9j),                             # toward the ward
    (-4-15j, 1-14j), (1-14j, 4-15j),           # beam above the south car
}

# Centre and long half-axis of each patch of surviving concrete. These
# cross the adjacent pours so both sides of a break uncover the same beam.
_WINDOWS = (
    (-14.73+.92j, .86+2.01j),
    (-13.14+9.96j, 2.46+.47j), (-1.04+7.86j, 2.24-.24j),
    (9.46+.91j, .87+2.24j), (12.32+4.03j, 2.24-1.11j),
    (11.42-4.99j, 2.21+.46j), (10.37-1.57j, .46-2.20j),
    (4.29-10.43j, 1.72+1.82j), (-8.83-9.62j, -.58+2.27j),
    (-.44-14.76j, 3.18+.48j),
)


def _local(x, z):
    return complex(x*C-z*S, x*S+z*C)


def _world(p):
    return world(p.real, p.imag)


# Recess the underside at the luminous seams. The exposed lip of the shell
# tapers back to the ceiling so even the smaller hearts show through.
_CRATERS = [(_local(b.x, b.z), 1.64) for b in BAYS]
_CRATERS.extend((p, 1.24) for _, p, *_ in canopy._SITES)
_CRATERS.extend((_local(x, z), 1.12) for _, x, _, z in canopy.rifts())


def _limit(p):
    u, v = p.real, p.imag
    # Rise into the slab above the inclined boundaries.
    n = min(12.9, max(4.55, 11.6 - .76*max(0, u-7)), 12.5 - .5*max(0, -18-u))
    s = min(15.7, 14.5 - .66*max(0, u-12), max(4.7, 12.5 - 2*max(0, -8-u)))
    edge = max(v-n, -v-s, (abs(u)-25.44)*.76, abs(v)*1.13 + abs(u)-29)
    # A second dune creeps in beside the west vehicle.
    limit = max(3.085 + .54*max(0, edge), 3.46 - .24*abs(p+23.4-4j),
                3.45 - .14*abs(p+25+3j))
    # From the east slope leave a view along the joint to the first pearl.
    if u > 24:
        limit = max(limit, 4.36 - .74*abs(v-.455) - .8*max(0, 25.7-u))
    for center, radius in _CRATERS:
        d = abs(p-center)
        if d < radius*1.9:
            recess = radius*(1 + .064*sin(4*u+v) + .062*cos(u-5*v))
            limit = max(limit, 4.64 - 1.22*max(0, d/recess-.38))
    return min(limit, 4.743)


def _erosion(p):
    # The parallel ducts rise through a fracture over the north crates.
    # A scalloped lip cuts diagonally across their flanges, leaving a
    # lower shoulder on the side facing the glow of the middle well.
    u, v = p.real - 6.09, p.imag - 6.06
    if abs(u) > 4. or abs(v) > 5.:
        return 0.
    d = abs(complex(u/2.54, (v+.53*u)/2.45))
    edge = d + .052*sin(4*u-2*v) + .043*cos(3*u+3*v)
    # Compress the existing relief towards its own roof. A level cut
    # would leave coincident faces between the two runs of metal.
    w = max(0., min(1., (1.15-edge)/.48))
    # A shallow bite at the far shoulder keeps the end of the last
    # tooth above the painted number on the chamfered pier.
    notch = .065*max(0., 1.-abs(p-3.49-5.8j)**2/.37)
    return max(.987*w*w*(3.-2*w), notch)


def _interior(origin, p):
    # The two approach runs are centred beyond U ±18. Some of their
    # long shoulders overlap the interior. Keep each complete pour on
    # its original profile, all the way to the buried edge.
    return abs(origin.real) < 18 and abs(p.real) < 17


def _wear(origin, p):
    # Leave the measured openings around the ducts and lift alone.
    # Elsewhere the old laminae stand proud in a few narrow flutes
    # before tapering back into the slab, with a torn, oblique margin.
    existing = _erosion(p)
    if existing or not _interior(origin, p) or _at_lift(p, 1.25):
        return existing
    nearest = 1.27
    for head, axis in _WINDOWS:
        if abs(p-head) > 1.47*abs(axis):
            continue
        q = (p-head)/axis
        across = q.imag + .074*sin(4*q.real+.38*head.imag)
        edge = abs(complex(q.real, 1.74*across))
        edge += .075*sin(3.2*p.real+1.8*p.imag)+.044*cos(5.1*p.imag-p.real)
        nearest = min(nearest, edge)
    # All samples inside the break end 28 mm inside the actual ceiling.
    w = min(1., (1.27-nearest)/.70)
    return w*w*(3.-2.*w)


def _rise(p):
    # The concrete below the east ramp starts climbing at the joint
    # (26.04, V). Give both edges and tooth collars the same rise.
    return .0089*max(0., p.real-26.04)


def _fracture(p, t, u, seed):
    # Dissolution picks out a family of inclined fissures. The resistant
    # shoulders break in steps, with a much thinner skirt on exposed slab.
    edge = abs(u)
    phase = 4.3*p.real + 1.65*p.imag + .64*sin(3.21*p.imag+seed)
    hollow = .5+.5*cos(phase)
    # Dissolved pockets interrupt the long ribs. Grouping the smaller
    # scales inside a pocket keeps the stronger raised folds continuous.
    rib = .5+.5*cos(2.15*phase + .67*sin(seed-9*t)+.71*sin(4*p.imag))
    gouge = max(0., (hollow-.64)/.36)**2
    flake = max(0., (rib-.52)/.48)**2
    cut = .025+.154*gouge+(.049+.051*hollow)*flake
    cut += .078*max(0., sin(5.2*p.imag-.89*phase))
    cut += .79*max(0., edge-.63)**.61 + .16*edge**4
    # Keep the protected mineral seats intact and feather the transition.
    distance = min(abs(p-c) for c, _ in _CRATERS[:3])
    return min(.86, cut)*max(0., min(1., (distance-1.10)/.51))


def _sheet(mesh, rows, seed):
    # An open strip with all four borders buried in concrete. Follow
    # cross-section arc length outwards from the spine. Rolling the whole
    # texture once around every section would smear the deeper folds.
    from make_pack import cross, difference, unit
    start = len(mesh.points)
    n, m = len(rows), len(rows[0])
    run = [0.]
    for a, b in zip(rows, rows[1:]):
        run.append(run[-1]+sum(dist(p, q) for p, q in zip(a, b, strict=True))/m)
    for i, row in enumerate(rows):
        v = (run[i]-.5*run[-1])/.70+.25*cos(seed)
        arc = [0.]
        for a, b in zip(row, row[1:]):
            arc.append(arc[-1]+dist(a, b)/.70)
        for j, p in enumerate(row):
            across = unit(difference(row[min(m-1, j+1)], row[max(0, j-1)]))
            along = difference(rows[min(n-1, i+1)][j], rows[max(0, i-1)][j])
            normal = unit(cross(across, along))
            tangent = unit(cross(normal, across))
            uv = (arc[j]-arc[m//2]+.35*sin(seed), v)
            mesh.vertex(p, normal, across, tangent, uv)
            if i+1 < n and j+1 < m:
                a = start + i*m + j
                mesh.indices.extend((a, a+1, a+m, a+m, a+1, a+m+1))


def _at_lift(p, reach):
    # Keep the surveyed angular samples at the open car. Even a narrow
    # rib must clear the track for its entire descent.
    x, z = _world(p)
    u, _, d = lift.local(x, 3.8, z)
    return abs(u) < .79+reach and -.19-reach < d < 2.24+reach


# A short break in the edge of a pour, in the same frame as the benches.
# First point is the tallest blade. The vector follows the split towards
# the last few thin teeth. Leave long, quiet runs between scars, especially
# along the high side of the sand and across the openings in the ducts.
_BREAKS = {
    'mouth': ((-21.1+2.83j, 1.12-.46j), (-19.91+1.93j, .53-.79j),
              (-18.91-2.27j, -1.63+.24j), (-21.46+5.73j, -.34-.91j)),
    'elbow': ((-17.12+3.46j, .83-.75j), (-13.74+1.72j, 1.37+.65j),
              (-14.86-4.77j, .59-.93j), (-11.51-6.64j, -1.14+.27j),
              (-10.79+3.82j, -.47-1.29j)),
    'shaft': ((-7.86+3.72j, -.83-.24j), (-5.67-5.31j, 1.33+.62j),
              (-2.23-4.4j, -.35+1.13j), (1.66-2.54j, .87-.25j),
              (.14+3.31j, 1.32-.55j)),
    'cornice': ((-18.81+8.37j, 1.01+.36j), (-13.27+10.53j, 1.28+.32j),
                (-10.18+7.82j, .84-1.43j), (-9.63+11.79j, -.79-.35j)),
    'return': ((-6.24+7.02j, -.81+.77j), (-2.52+9.36j, .72-.43j),
               (-.81+5.28j, 1.04-.62j), (8.53+7.46j, .64-.19j),
               (11.57+6.01j, -.57-.96j)),
    'pillar': ((6.83+2.67j, 1.16+.42j), (9.67+3.74j, .38-.92j),
               (11.36+1.34j, -.31-1.42j), (12.31-1.03j, .92+.11j),
               (15.25+3.64j, .48-.89j)),
    'throat': ((2.34-6.32j, 1.15+.72j), (5.64-8.13j, -.39-1.14j),
               (7.41-4.36j, 1.32-.43j), (10.51-6.73j, .76+.59j),
               (14.63-2.33j, -1.42+.45j)),
    'east': ((16.62-4.22j, .56+1.09j), (19.9-3.78j, -.61+.74j),
             (20.18-1.44j, 1.07+.71j), (19.69+2.86j, .58-.33j),
             (17.08+4.38j, -1.02-.46j)),
    'fall': ((-10.22-7.78j, .33-1.13j), (-8.19-9.69j, .62-1.35j),
             (-6.62-12.31j, 1.03-.36j), (-2.34-12.73j, -.86-.19j),
             (-.54-14.26j, .82+.15j)),
    'bank': ((3.83-10.78j, -.43-.86j), (6.28-12.91j, 1.54+.33j),
             (10.94-11.97j, .93+.67j), (15.97-9.21j, .69+.44j),
             (18.23-8.61j, 1.18-.49j), (20.03-7.56j, -.67+.42j)),
}


@dataclass(frozen=True)
class Split:
    origin: complex
    head: complex
    run: complex

    def recess(self, p):
        # Dissolve the ledge between hard ridges. A diagonal, deep
        # notch above the last spall reveals its neck in silhouette.
        q = (p-self.head)/self.run
        if not -1.14 < q.real < 1.78 or abs(q.imag) >= 1.:
            return 0.
        along = q.real+.26*q.imag+.13*sin(5*q.imag)
        cut = max(0., 1.-abs(along-.68)*1.46)
        facet = max(0., 1.-abs(along+.37)*2.8)
        return max(.54*cut, .34*facet)*(1.-q.imag**2)**2

    def sculpt(self, surface, lod):
        if lod:
            return
        # A long raking tooth under a torn shelf, with a shorter fork
        # and a staggered, thinning edge. The finest pair grows out of
        # the same slot. Every root extends into the slab independently.
        rng = Random(f'cleavage {self.head}')
        vary = rng.uniform
        axis = self.run/abs(self.run)
        rake = vary(-.17, .23)
        seam = vary(.28, .81)
        # A few narrow, crooked pendants survive against bare concrete.
        # Most secondary branches have snapped away at those breaks.
        bare = _wear(self.origin, self.head)
        taper = 1.
        if _interior(self.origin, self.head) and not _at_lift(self.head, 1.5):
            taper = .78+.22*cos(2.6*self.head.real+.54*self.head.imag)
        for i in range(rng.randint(4, 7)):
            if not i:
                root = self.head
                width, drop = vary(.197, .264), vary(1.47, 1.70)
                sides = 8
                neck = vary(.393, .546)
                profile = ((0., 1.29), (.25, .79), (neck, .48), (neck+.065, .57),
                           (.829, .19), (1., .015))
            elif i < 3:
                root = self.head+self.run*(seam if i == 1 else -.25)+axis*1j*vary(-.11, .13)
                width, drop = vary(.092, .167), vary(1.03, 1.53)
                sides = 5
                profile = ((0., 1.17), (.49, .72), (.738, .42), (1., .027))
            else:
                root = self.head+self.run*vary(.26, 1.08)+axis*1j*vary(-.16, .17)
                width, drop = vary(.019, .089), vary(.72, 1.49)
                sides = 4 if i < 5 else 3
                profile = ((0., 1.), (.61, .52), (1., .036))
            seed = vary(0., tau)
            reach = axis*complex(rake+vary(-.12, .09), vary(-.09, .11))
            if bare > .46 and i not in (0, 3):
                continue
            if taper < .73 and i not in (0, 1, 4):
                continue
            width *= taper*(1.-.24*bare)
            if _at_lift(root, .58) or any(abs(root-c) < 1.4*r+.37 for c, r in _CRATERS):
                continue
            tip = root+reach
            if _erosion(root) or _erosion(tip):
                continue
            drop = min(drop, 4.722-max(_limit(root), _limit(tip)))
            if drop < .54:
                continue
            rings = []
            for t, size in profile:
                ring = []
                # The blade bends on a weak plane then straightens out
                # into a sharp point. Deep V grooves continue down one
                # side of the break, with a flint-like bevel opposite.
                shift = width*sin(pi*t)*complex((.38+.53*bare)*cos(seed), .19*sin(2*seed))
                centre = root-self.origin + reach*(2*t-t*t) + axis*shift
                for j in range(sides):
                    a = tau*j/sides
                    crest = max(0., cos(a+seed+.57*t))**4
                    r = width*size*(.84+.23*cos(3*a+seed)+.26*crest)
                    offset = complex(cos(a), (.36+.21*t)*sin(a))
                    x, z = _world(centre+axis*offset*r)
                    h = 4.754-drop*(t+.076*cos(a-seed)*sin(pi*t))
                    ring.append((x, h, z))
                rings.append(ring)
            surface.spire(rings, profile, seed, width, drop, -1,
                          surface.stone_uv(rings, seed, .56))


@dataclass(frozen=True)
class Bench:
    origin: complex
    center: complex
    axis: complex
    length: float
    width: float
    seed: float
    splits: tuple[Split, ...] = ()

    def section(self, t, u):
        # The flutes follow the fall line. Their outer lips break up into
        # shelves which reappear at different heights on adjacent benches.
        k = self.seed
        d = (t-.5)*self.length
        envelope = sin(t*tau*.5)**.42
        offset = .27*sin(d*1.25+k) + .11*cos(d*2.35-k)
        w = self.width*(.17+.83*envelope)*(1+.1*cos(2.4*d+k)+.043*sin(4.4*d-k))
        p = self.center + self.axis*complex(d, offset + w*u)
        flute = 2.64*u + .42*sin(d*1.58+k)
        scallop = .112*cos(3.1*d+k+flute) + .042*sin(5*d-flute*2)
        terrace = sin(2.23*flute-k)
        tier = .125*terrace + .047*cos(3.9*flute+1.4*d)
        fall = (1.22 + tier + scallop + .127*sin(d*1.57+k))*envelope
        fall *= max(0, 1-abs(u)**3)**.47
        top = 4.754 + .004*(1-u*u)
        # Roll the stone back at the tips of the draperies. A hard cut
        # at the height of the banks would leave a level, sawn-off edge.
        depth = top - _limit(p)
        if fall > .87*depth:
            fall = depth*(1 - .13*exp((.87-fall/depth)/.13))
        return p, top-fall

    def sculpt(self, surface, lod):
        # Sample broad shelves more finely across the flutes. Always
        # include the spine and both buried margins even at a distance.
        sides = (13, 9, 5)[lod] if self.width >= 1.52 else (11, 7, 5)[lod]
        steps = ceil(self.length*(2.65, 1.53, .78)[lod])
        # The short turn above the crates follows two exposed steel
        # edges. Keep that cut and the clearance at the lift unchanged.
        if lod == 0 and abs(self.center-6-6j) < 3.5:
            sides, steps = 19, ceil(self.length*3.74)
        elif lod == 0 and _at_lift(self.center, .5*self.length + self.width + .72):
            sides = 15 if self.width >= 1.52 else 13
            steps = ceil(self.length*3.15)
        elif lod == 0 and abs(self.center.real) > 20:
            # Keep the exposed scallops on approach. At the high outer
            # corners the folds flatten into the slab within a few cm.
            sides, steps = 15, ceil(self.length*3.24)
        rows = []
        for i in range(steps+1):
            t = i/steps
            row = []
            for j in range(sides):
                u = 1-2*j/(sides-1)
                u += .17*u*(1-u*u)
                p, y = self.section(t, u)
                y += (4.754-y)*_fracture(p, t, u, self.seed)
                wear = _wear(self.origin, p)
                if not lod and self.splits and not wear and y < 4.65 and not _at_lift(p, .68):
                    cut = max(s.recess(p) for s in self.splits)
                    if cut and all(abs(p-c) > r for c, r in _CRATERS):
                        y += min(.42, 4.754-y)*cut
                y += (4.754-y)*wear
                x, z = _world(p-self.origin)
                row.append((x, y+_rise(p), z))
            rows.append(row)
        _sheet(surface, rows, self.seed)

    def teeth(self, rng):
        vary = rng.uniform
        t = .16
        while t < .88:
            u = vary(.36, .86)*rng.choice((-1, 1))
            for i in range(rng.randint(2, 4)):
                p, y = self.section(t+vary(-.06, .06), u+vary(-.12, .12))
                low = _limit(p)
                if y > 4.24 or low > 3.9:
                    continue
                foot = max(low + vary(.01, .16), y-vary(.28, .75))
                if y-foot < .085:
                    continue
                radius = vary(.16, .33) if i == 0 else vary(.046, .148)
                reach = self.axis*complex(vary(-.1, .1), u*vary(.05, .16))
                seed = vary(0, tau)
                # Recess only after sampling so the remaining flutes and
                # every later bench keep their original silhouettes.
                wear = _wear(self.origin, p)
                if wear > .56:
                    continue
                y += (4.754-y)*wear
                foot += (4.754-foot)*wear
                # Where the headroom limit sheared off a group of
                # squat ends at one height, expose the fluted shoulder
                # and let an occasional narrow straw finish the seam.
                if _interior(self.origin, p) and not _at_lift(p, .85):
                    if y-foot < .79*radius:
                        continue
                    radius = min(radius, (.44+.095*sin(seed))*(y-foot))
                    reach *= min(1., (y-foot)/.31)
                yield Tooth(p-self.origin, self.axis, y, foot, radius, reach, seed,
                            _rise(p), self.origin)
            t += vary(.63, 1.11)/self.length


@dataclass(frozen=True)
class Tooth:
    center: complex
    axis: complex
    shoulder: float
    foot: float
    radius: float
    reach: complex
    seed: float
    rise: float
    origin: complex

    def sculpt(self, surface, lod):
        if self.radius < (0., .18, .28)[lod]:
            return
        sides = (6, 4, 3)[lod] if self.radius > .18 else 4
        # Hold the fluted shoulder out until it breaks through the shelf,
        # then pinch it into a chisel edge. The open ring sits in concrete.
        collar = self.shoulder+.08
        top = 4.754+self.rise
        profile = [(top, 1.08), (collar, .92), (self.foot, .056)]
        # A flared arrest line grows into the old shoulder on one side,
        # while the other breaks off and exposes the narrow wet spine.
        at_lift = _at_lift(self.center+self.origin, self.radius*1.6+abs(self.reach))
        if lod == 0 and self.radius >= .15 and at_lift:
            profile.insert(2, (.54*collar+.46*self.foot, .39))
        elif lod == 0 and self.radius >= .15:
            sides = 7 if self.radius > .254 else 6
            length = collar-self.foot
            neck = .28+.083*cos(4*self.seed)
            broken = .105+.063*cos(3*self.seed)
            # Span the buried root directly. Keep the two close rows
            # which break the wet ridge, and the off-axis torn lip.
            profile = [(top, 1.08), (collar, .92), (collar-neck*length, .55),
                       (collar-(neck+.094)*length, .59),
                       (self.foot, broken)]
            if length > .42:
                profile.insert(-1, (collar-.82*length, .23))
        rings, lengths = [], []
        for y, r in profile:
            t = (top-y)/(top-self.foot)
            weight = max(0, (collar-y)/(collar-self.foot))
            center = self.center + self.reach*weight
            ring = []
            for i in range(sides):
                a = self.seed + tau*i/sides
                ribs = 1 + .21*cos(3*a+t) + .09*sin(5*a-self.seed)
                if not at_lift:
                    lane = a+.52*sin(self.seed+2.42*weight)
                    groove = max(0., cos(lane*2+self.seed))**5
                    seam = max(0., cos(lane-1.6*self.seed))**8
                    ribs += .23*seam-.20*groove*sin(pi*weight)-.05
                offset = self.axis*complex(cos(a), .69*sin(a))
                x, z = _world(center + offset*(r*self.radius*ribs))
                # The shortest side of the torn tip retreats upwards.
                # The longest still ends at the original surveyed foot.
                chip = (.5-.5*cos(a-self.seed))*min(.112*(collar-self.foot), .22*self.radius)
                ring.append((x, y+chip*weight**5, z))
            rings.append(ring)
            lengths.append((t, r))
        if lod == 0 and not at_lift and self.radius < .15:
            # Minor flutes finish in a pin under 9 mm in radius. Keep
            # the full shoulder and close it onto a single wet point.
            surface.spire(rings, lengths, self.seed, self.radius, top-self.foot, -1,
                          surface.stone_uv(rings, self.seed, .56))
            return
        surface.rings(rings, lengths, self.seed, self.radius, top-self.foot,
                      profile_uv=surface.stone_uv(rings, self.seed, .56))


@dataclass(frozen=True)
class Scab:
    """A broken flake spreading out of one of the slab joints."""
    root: complex
    origin: complex
    axis: complex
    half: float
    width: float
    depth: float
    seed: float

    def sculpt(self, surface, lod):
        if self.half < (0., .25, .385)[lod]:
            return
        # Keep a sample on the raised lip at u = -.16 when pruning
        # either the smaller flakes or the distant layers.
        detail = max(lod, 1) if self.half <= .20 else lod
        if not lod and abs(self.root.real) < 20:
            # The shallow scars between the deep wings do not need a
            # second pair of chipped edges on each side of the spine.
            if self.half < .18:
                detail = 2
            elif self.half < .34:
                detail = 1
        n = (6, 4, 3)[detail]
        steps = ((-1., -.76, -.43, -.16, .22, .71, 1.),
                 (-1., -.71, -.16, .52, 1.), (-1., -.16, .78, 1.))[detail]
        rows = []
        for i in range(n+1):
            t = i/n
            phase = t*12+self.seed
            lobe = sin(t*tau*.5)**.59
            breadth = (.28+.72*lobe)*self.width*(1.+.21*sin(phase)+.12*cos(3*phase))
            row = []
            for u in steps:
                drift = .24*sin(5*t+self.seed)+.18*t
                p = self.root + self.axis*complex((1-2*t)*self.half, breadth*(u+drift))
                tooth = max(0., cos(phase + .73*u))**4
                shear = .57+.17*sin(phase*.61+u)+.14*tooth+.12*cos(7*u+phase*.47)
                # The outer chip thins suddenly where its fluted spine
                # breaks. Bare spots reveal the pour line through the film.
                weight = lobe*max(0., 1-abs(u)**3)**.5
                d = self.depth*weight*(shear+.34*max(0., 1-abs(u+.16)*5))
                y = 4.747 + _rise(p) - d - .019*weight
                x, z = _world(p-self.origin)
                row.append((x, y, z))
            rows.append(row)
        _sheet(surface, rows, self.seed)


# The exposed margins at the ends of the run and along the seams between
# pours. The fracture mostly dies out after a few metres, leaving clusters
# of overlapping chips and parallel, much fainter scars on the bare wing.
_JOINTS = {
    'east': ((28.78-3.54j, 26.13-2.24j), (28.57-1.22j, 25.61-1.61j),
             (28.66+1.93j, 26.15+1.82j), (24.27+2.01j, 20.86+1.72j)),
    'mouth': ((-26.72-1.76j, -24.44-.48j), (-26.63+3.4j, -23.82+3.63j)),
    'elbow': ((-18.7+2.04j, -16.03+3.62j), (-13.6+1.81j, -10.14+.68j)),
    'shaft': ((-9.62-.96j, -7.46+.15j), (-3.38+1.69j, -1.84+.86j)),
    'return': ((-3.93+5.25j, -1.64+4.94j), (2.76+8.27j, 4.52+9.34j)),
    'fall': ((-8.73-7.43j, -7.3-9.08j), (-4.78-13.44j, -2.72-14.33j)),
    'bank': ((2.5-10.83j, 2.84-8.36j), (9.02-13.38j, 10.77-12.31j)),
    'throat': ((13.23-5.31j, 15.58-4.77j), (8.22-7.28j, 6.43-7.21j)),
}


def _scales(name, origin):
    rng = Random('joint '+name)
    for start, end in _JOINTS.get(name, ()):
        axis = (end-start)/abs(end-start)
        for side in (0., .23):
            d = rng.uniform(.0, .23)
            while d < abs(end-start):
                offset = side + .056*sin(5.5*d)+rng.uniform(-.041, .041)
                p = start + axis*complex(d, offset)
                size = rng.uniform(.17, .46)*(.48 if side else 1.)
                angle = rng.uniform(-.27, .27)
                yield Scab(p, origin, axis*complex(cos(angle), sin(angle)), size,
                           size*rng.uniform(.31, .75), .037+.16*size, rng.random()*tau)
                d += size*rng.uniform(.83, 2.88) + (.17 if side else .0)


def groups():
    for name, runs in _RUNS.items():
        rng = Random('limestone:' + name)
        points = [p for _, *path in runs for p in path]
        origin = sum(points)/len(points)
        splits = tuple(Split(origin, p, run) for p, run in _BREAKS[name])
        shapes = []
        for width, *path in runs:
            for a, b in zip(path, path[1:]):
                axis = (b-a)/abs(b-a)
                bench = Bench(origin, (a+b)*.5, axis, abs(b-a)+1.98, width,
                              rng.random()*tau, splits)
                cluster = [bench, *bench.teeth(rng)]
                if (a, b) in _DRY:
                    continue
                if name == 'shaft' and a == -7+3j:
                    # Carry the entire seam west of the open car, keeping
                    # the original random stream for the adjacent spans.
                    cluster = [replace(s, center=s.center-1.11j*axis) for s in cluster]
                shapes.extend(cluster)
        shapes.extend(splits)
        shapes.extend(_scales(name, origin))
        yield 'vault_' + name, *_world(origin), shapes


def grow(surface, shape, lod):
    shape.sculpt(surface, lod)


def check_position(group, x, y, z):
    p = _local(group.x+x, group.z+z)
    assert 3.0 < y < 4.76+_rise(p) and abs(p.real) < 31 and -21 < p.imag < 18, (group.name, p, y)
    if group.name == 'vault_shaft':
        u, _, d = lift.local(group.x+x, y, group.z+z)
        assert abs(u) > .74 or d < -.14 or d > 2.19, (group.name, u, y, d)
