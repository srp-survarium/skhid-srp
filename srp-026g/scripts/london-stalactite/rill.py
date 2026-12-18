"""Water escaped under a still closed lift. The pavement carries its course.

Local +real runs out under the leaves, +imaginary along their sill. Only
the sheltered seam at the door grows high. A broad gap below the pool
shows where the next surge washed the front out of an older dam.
"""
from dataclasses import dataclass
from math import cos, sin, tau

from lamina import seam


SILL = 1.48-4.15j
OUT = complex(.806, .592)
OUT /= abs(OUT)
# The photograph looks down the flow in reverse, from the broken stripe
# at the tail to the hinge of the closed pair. Leave the wet centre open.
# Each bank is a path of (outward, across, half-width, crest height).
BANKS = (
    ((-.105, -.22, .185, .156), (.09, -.35, .206, .185), (.32, -.39, .186, .097),
     (.62, -.54, .146, .056), (.86, -.54, .102, .042), (.99, -.46, .039, .017)),
    ((-.091, .166, .138, .211), (.11, .248, .204, .133), (.258, .41, .131, .092),
     (.482, .45, .123, .085), (.758, .626, .136, .043), (1.14, .703, .074, .034),
     (1.33, .661, .038, .012)),
    ((.26, -.033, .063, .061), (.61, -.107, .087, .069), (.785, -.09, .071, .044),
     (.945, .067, .055, .029), (1.213, .094, .046, .022), (1.36, .016, .025, .014)),
    # Diverging rims around the old rust pool. The downstream left bank
    # fractures into a ladder of much thinner, overhanging lips.
    ((.78, -.354, .036, .015), (1.13, -.324, .114, .064), (1.424, -.18, .133, .078),
     (1.798, -.178, .11, .066), (2.12, -.283, .093, .051), (2.46, -.27, .112, .046),
     (2.66, -.36, .074, .047), (2.983, -.30, .081, .043), (3.213, -.09, .035, .028)),
    ((.832, .452, .018, .013), (1.23, .548, .061, .031), (1.57, .969, .136, .046),
     (1.739, 1.196, .123, .061), (2.02, 1.261, .149, .074), (2.345, 1.42, .16, .056),
     (2.71, 1.412, .066, .042), (2.93, 1.664, .059, .039), (3.317, 1.704, .031, .021)),
    ((1.461, 1.061, .019, .011), (1.813, 1.443, .082, .041), (2.207, 1.566, .065, .038),
     (2.395, 1.721, .037, .025), (2.516, 1.754, .023, .017)),
    ((2.793, .928, .025, .017), (3.027, 1.253, .118, .068), (3.271, 1.284, .108, .081),
     (3.476, 1.159, .118, .062), (3.616, .907, .13, .076), (3.651, .67, .062, .047),
     (3.558, .562, .024, .023)),
    ((3.067, -.46, .036, .021), (3.359, -.32, .097, .045), (3.478, -.066, .091, .049),
     (3.779, .108, .042, .027), (3.889, .319, .03, .014)),
    # A thin tongue overrides the worn parking paint. Gaps at the tips
    # let the original yellow line reappear through the calcite.
    ((3.518, .952, .047, .029), (3.926, .866, .091, .053), (4.146, .934, .102, .061),
     (4.389, .862, .071, .047), (4.674, .924, .069, .042), (4.798, 1.072, .057, .028),
     (5.018, 1.116, .036, .017)),
    ((3.867, .737, .019, .015), (4.20, .656, .062, .05), (4.48, .705, .047, .041),
     (4.898, .567, .083, .034), (5.119, .389, .076, .042), (5.32, .336, .028, .015)),
    ((4.873, 1.215, .026, .016), (5.18, 1.229, .057, .041), (5.589, 1.047, .048, .043),
     (5.828, 1.124, .041, .023), (6.086, 1.052, .017, .013)),
    ((5.096, .252, .017, .012), (5.354, .158, .058, .042), (5.718, .183, .044, .031),
     (5.957, .012, .032, .027), (6.24, -.103, .023, .017)),
)


@dataclass(frozen=True)
class Bank:
    knots: tuple
    phase: float

    def sections(self, lod):
        # Shared stations keep the light just under the inner lip at
        # every distance. The ridges wander on two different scales.
        stride = (5, 3, 2)[lod]
        distance = 0.
        last = len(self.knots)-2
        for i in range(last+1):
            a, b = self.knots[i:i+2]
            before, after = self.knots[max(0, i-1)], self.knots[min(i+2, last+1)]
            p, q = complex(*a[:2]), complex(*b[:2])
            u = .5*(q-complex(*before[:2]))
            v = .5*(complex(*after[:2])-p)
            for k in range(stride+int(i == last)):
                t = k/stride
                bend = u*(1-t)-v*t
                pos = p+(q-p)*t*t*(3-2*t)+t*(1-t)*bend
                tangent = (q-p)*6*t*(1-t)+(1-2*t)*bend-(u+v)*t*(1-t)
                side = 1j*OUT*tangent/abs(tangent)
                r = distance+t*abs(q-p)
                w = self.phase+17*r
                size = (1-t)*a[2]+t*b[2]
                lift = (1-t)*a[3]+t*b[3]
                fade = min(1., (i+t)*3, (last+1-i-t)*3)
                centre = OUT*pos+side*size*(.177*sin(w)+.083*sin(3.2*w))
                width = size*(.92+.113*cos(1.38*w)+.082*sin(2.33*w))
                h = lift*fade*(.9+.164*cos(w+.21)+.098*sin(1.65*w))
                yield centre, side*width, h, r
            distance += abs(q-p)

    def lip(self, station, u, level):
        p, side, height, r = station
        phase = self.phase+u+23*r
        # Outer rows turn below the actual asphalt at .579–.581 m.
        y = .563+level*(height+.013)*(.93+.089*sin(phase)+.066*cos(phase*2.88))
        return p+side*u, y

    def grow(self, surface, lod):
        profile = ((-1., 0.), (-.71, .31), (-.46, .7), (-.21, .43),
                   (.05, .69), (.38, 1.), (.61, .89), (.54, .42), (1., 0.))
        if lod:
            profile = tuple(profile[k] for k in ((0, 2, 3, 5, 6, 8) if lod == 1 else (0, 2, 5, 8)))
        rows = []
        for station in self.sections(lod):
            row = []
            for u, level in profile:
                p, y = self.lip(station, u, level)
                uv = (self.phase*.39+.197*u+.051*level, station[3]*.987)
                row.append(((p.real, y, p.imag), uv))
            rows.append(row)
        surface.sheet(rows)


@dataclass(frozen=True)
class Cup:
    """A soda straw snapped through the fluted shoulder, open to the slab."""
    q: complex
    radius: float
    height: float
    tilt: complex
    phase: float

    def grow(self, surface, lod):
        if self.radius < (0., .045, .081)[lod]:
            return
        n = (17, 10, 7)[lod]
        # Climb the outer wall, roll over the uneven rim, then descend
        # inside it. The dark slot between the banks is left intact.
        profile = ((0., 1.65), (.29, .92), (.68, .84), (.96, 1.07),
                   (1., .91), (.89, .72), (.58, .63), (0., .49))
        if lod:
            profile = (profile[0], profile[1], profile[3], profile[5], profile[7])
        rows = []
        for j, (t, r) in enumerate(profile):
            row = []
            for i in range(n+1):
                a = -tau*i/n
                k = a+self.phase
                notch = max(0., cos(k))**6
                rise = .84+.13*sin(3*k)+.042*sin(7*k)-.54*notch
                fluting = 1.+.117*sin(5*k-.49*t)+.079*sin(3*a+1.6*t)
                radius = self.radius*r*fluting
                p = OUT*(self.q+self.tilt*(t*t*rise)+radius*complex(.71*cos(a), sin(a)))
                h = .559+self.height*t*rise
                row.append(((p.real, h, p.imag), (i/n+self.phase, .73*j/(len(profile)-1))))
            rows.append(row)
        surface.sheet(rows)


@dataclass(frozen=True)
class Exposed:
    edge: Bank
    a: float
    b: float
    thickness: float

    def grow(self, surface, lod):
        sections = list(self.edge.sections(lod))
        n = len(sections)-1
        lo, hi = max(1, round(n*self.a)), min(n-1, round(n*self.b))
        trace = [self.edge.lip(s, .38, 1.) for s in sections[lo:hi+1]]
        if len(trace) >= 2:
            seam(surface, trace, self.thickness, self.edge.phase)


RIMS = tuple(Bank(path, .8+2.473*i) for i, path in enumerate(BANKS))


def groups():
    cups = [
        Cup(.077-.156j, .138, .398, -.085+.09j, .276),
        Cup(.131-.032j, .067, .224, .035+.045j, 1.59),
        Cup(.066+.291j, .102, .31, -.047+.06j, 2.26),
        Cup(.31+.261j, .065, .201, .072-.024j, 3.19),
        Cup(.375+.302j, .031, .118, .061+.014j, 4.39),
        Cup(.18-.368j, .053, .178, .037-.008j, 1.721),
    ]
    # Broken-out mouths survive in little groups in the lee of three
    # bends, well below a boot. Scour the downstream side bare.
    for j in (3, 4, 6, 8):
        bank = RIMS[j]
        p, side, h, _ = list(bank.sections(0))[7]
        for k in range(3 if j == 6 else 2):
            z = bank.phase+3.46*k
            r = (.041-.009*k)*(.95+.22*sin(z))
            q = (p+side*(.91+.51j*k))/OUT
            cups.append(Cup(q, r, min(.108, h+.052-.011*k), .013*complex(cos(z), sin(z)), z))
    yield 'rill_sill', SILL.real, SILL.imag, [*RIMS, *cups]


def grow(surface, shape, lod):
    shape.grow(surface, lod)


def inclusions(name, x, z):
    # The slow pulse inside the lift still shows through two lips of
    # the pool. Leave a dark stretch across the middle of the water.
    for i, a, b, width in ((0, .13, .52, .020), (1, .10, .48, .012),
                           (4, .44, .68, .013), (6, .35, .63, .016), (9, .18, .42, .008)):
        yield Exposed(RIMS[i], a, b, width)


def check_position(group, x, y, z):
    q = complex(x, z)/OUT
    assert -.35 < q.real < 6.42 and -.99 < q.imag < 1.97
    assert .53 < y < (1.03 if q.real < .56 else .735)
