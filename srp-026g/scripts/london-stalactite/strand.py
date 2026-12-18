"""Broken high-water marks on the southern drift and the ward's worn asphalt."""
from dataclasses import dataclass
from math import cos, dist, sin

from lamina import seam
from wrecks import facet


ORIGIN = -5.9-19.98j

# Sand heights in mm on the shared parking mesh. Half-metre samples,
# X from -9 to -3, Z from -22.5 to -18.5. The lowest fragments at the
# foot of the sleeping ward are on a separate, almost flat asphalt face.
SAND = (
    (3899, 3902, 3908, 3915, 3921, 3892, 3816, 3714, 3597, 3458, 3319, 3185, 3053),
    (3553, 3555, 3562, 3568, 3575, 3582, 3559, 3423, 3284, 3145, 3007, 2873, 2741),
    (3207, 3209, 3217, 3229, 3242, 3254, 3226, 3100, 2972, 2833, 2694, 2560, 2428),
    (2901, 2855, 2869, 2902, 2914, 2926, 2894, 2767, 2641, 2514, 2382, 2248, 2100),
    (2556, 2490, 2491, 2528, 2564, 2598, 2561, 2435, 2315, 2202, 2089, 1908, 1759),
    (2190, 2125, 2114, 2147, 2170, 2193, 2189, 2164, 2051, 1938, 1789, 1600, 1419),
    (1842, 1781, 1745, 1722, 1733, 1754, 1735, 1716, 1697, 1674, 1491, 1311, 1131),
    (1517, 1448, 1422, 1410, 1426, 1439, 1451, 1469, 1487, 1444, 1320, 1141, 961),
    (1330, 1279, 1271, 1270, 1286, 1298, 1307, 1315, 1325, 1216, 1092, 968, 846),
)


def grade(p):
    if p.imag > -15:
        return .600+.00408*(p.real+5)-.00245*(p.imag+13.12)
    u, v = 2*(p.real+9), 2*(p.imag+22.5)
    i, j = min(11, int(u)), min(7, int(v))
    a, b = SAND[j:j+2]
    x, z = u-i, v-j
    return .001*((a[i]*(1.-x)+a[i+1]*x)*(1.-z)+(b[i]*(1.-x)+b[i+1]*x)*z)


def vertex(p, y):
    q = p-ORIGIN
    return q.real, y, q.imag


@dataclass(frozen=True)
class Course:
    # XZ along the crest from west to east, half width, and rise above
    # the host. A sheared section slopes back under the exposed knife edge.
    stations: tuple[tuple[complex, float, float], ...]
    shear: float
    phase: float

    def spans(self, lod):
        steps = (3, 2, 1)[lod]
        run = 0.
        last = len(self.stations)-2
        for i, (a, b) in enumerate(zip(self.stations, self.stations[1:])):
            p, width, rise = a
            q, w, h = b
            for j in range(steps+int(i == last)):
                t = j/steps
                s = run+t*abs(q-p)
                wave = 12.3*s+self.phase+.36*sin(4*s)
                notch = max(0., cos(.61*wave-1.6))**12
                breadth = (width+t*(w-width))*(.96+.094*cos(1.71*wave))
                height = (rise+t*(h-rise))*(.91+.14*sin(wave)-.35*notch)
                offset = breadth*(.123*sin(wave)+.038*sin(3.12*wave))
                edge = p+(q-p)*t+complex(self.shear, 1.)*offset
                end = min(1., (i+t)*3., (last+1-i-t)*3.)
                yield edge, breadth, height, end
            run += abs(q-p)

    def point(self, span, across, tier):
        p, width, h, fade = span
        at = p+complex(self.shear, 1.)*(across*width)
        # Close both ends beneath the sand and let the apron reappear
        # in short tongues where a fracture stops the main crest.
        bed = grade(at)
        level = h*tier if tier >= 0. else -.079
        return at, bed-.079+fade*(level+.079)


# The upper provenance is visible in short isolated ledges. The wide
# lower ledge has split at the same angle and shed material down to
# the buried threshold. Leave the chute behind the open car exposed.
CUT = Course((
    (-7.318-19.801j, .094, .061), (-7.019-19.964j, .218, .103),
    (-6.818-20.213j, .314, .145), (-6.653-20.189j, .337, .123),
    (-6.382-20.306j, .397, .177), (-6.119-20.197j, .346, .151),
    (-5.916-20.233j, .387, .186), (-5.783-20.319j, .343, .164),
    (-5.617-20.289j, .278, .131), (-5.302-20.461j, .166, .076),
    (-5.037-20.808j, .122, .089), (-4.948-20.851j, .051, .027),
), -.13, 1.87)

COURSES = (
    CUT,
    Course((
        (-8.718-21.103j, .064, .052), (-8.417-21.212j, .186, .091),
        (-8.134-21.477j, .278, .127), (-7.914-21.506j, .197, .085),
        (-7.528-21.629j, .234, .111), (-7.271-21.545j, .178, .124),
        (-7.016-21.596j, .133, .092), (-6.718-21.422j, .044, .037),
    ), .17, 4.12),
    Course((
        (-6.532-21.481j, .047, .029), (-6.299-21.504j, .122, .081),
        (-5.953-21.741j, .243, .132), (-5.656-21.854j, .177, .105),
        (-5.336-21.799j, .195, .137), (-5.201-21.926j, .165, .114),
        (-4.898-22.012j, .219, .093), (-4.644-21.997j, .114, .087),
        (-4.386-22.184j, .046, .069),
    ), .04, 5.84),
    Course((
        (-8.798-19.869j, .069, .025), (-8.574-19.712j, .154, .059),
        (-8.129-19.612j, .278, .116), (-7.932-19.351j, .182, .095),
        (-7.627-19.335j, .173, .074), (-7.454-19.452j, .067, .055),
    ), -.21, 2.44),
    Course((
        (-6.932-19.538j, .061, .044), (-6.563-19.752j, .152, .084),
        (-6.191-19.847j, .146, .066), (-5.921-19.767j, .174, .106),
        (-5.638-19.875j, .138, .081), (-5.521-20.044j, .103, .052),
        (-5.282-20.068j, .036, .026),
    ), -.14, .26),
    Course((
        (-4.978-20.698j, .079, .044), (-4.762-20.819j, .194, .132),
        (-4.417-20.834j, .232, .153), (-4.189-21.109j, .181, .116),
        (-4.055-21.154j, .197, .128), (-3.701-21.054j, .124, .106),
        (-3.353-20.938j, .071, .052),
    ), .18, 3.11),
    Course((
        (-7.882-18.975j, .088, .048), (-7.534-18.824j, .147, .072),
        (-7.308-18.849j, .117, .099), (-6.967-19.073j, .124, .068),
        (-6.805-19.175j, .037, .033),
    ), .07, 6.12),
    Course((
        (-5.851-18.968j, .065, .046), (-5.679-18.859j, .175, .073),
        (-5.204-18.967j, .231, .119), (-5.072-19.112j, .222, .098),
        (-4.818-19.164j, .173, .083), (-4.639-19.417j, .086, .071),
        (-4.487-19.442j, .044, .031),
    ), .14, 4.58),
    # The remnant beside the ward is much lower. Keep the centre of
    # the path worn through, away from the flask and the mattress.
    Course((
        (-6.303-13.462j, .031, .016), (-6.182-13.507j, .068, .029),
        (-6.068-13.489j, .101, .039), (-5.959-13.331j, .084, .032),
        (-5.786-13.282j, .062, .026), (-5.638-13.302j, .026, .016),
    ), -.18, .86),
    Course((
        (-5.647-14.058j, .066, .019), (-5.462-14.048j, .102, .042),
        (-5.309-13.956j, .134, .048), (-5.211-13.812j, .103, .038),
        (-5.057-13.781j, .094, .036), (-4.885-13.858j, .034, .021),
    ), .22, 3.26),
    Course((
        (-4.569-13.693j, .034, .014), (-4.443-13.737j, .075, .029),
        (-4.321-13.716j, .113, .034), (-4.092-13.815j, .081, .027),
        (-3.964-13.829j, .024, .012),
    ), .03, 1.76),
)


@dataclass(frozen=True)
class Face:
    course: Course
    section: tuple[tuple[float, float], ...]

    def grow(self, mesh, lod):
        # The pale plate and the newly exposed cut end at precisely
        # the same stations. Their separate tangents keep the edge hard.
        spans = tuple(reversed(tuple(self.course.spans(lod))))
        rows = []
        section = self.section
        if lod:
            section = section[0], section[len(section)//2], section[-1]
        for offset, level in section:
            row = []
            u = .46*cos(self.course.phase)
            for i, span in enumerate(spans):
                p = vertex(*self.course.point(span, offset, level))
                if row:
                    u += dist(p, row[-1][0])/.67
                if not rows:
                    v = .48*sin(self.course.phase)
                else:
                    before, uv = rows[-1][i]
                    v = uv[1]+dist(before, p)/.67
                row.append((p, (u, v)))
            rows.append(row)
        mesh.sheet(rows)


@dataclass(frozen=True)
class Break:
    def grow(self, mesh, lod):
        # Hairline of exposed nacre only inside the youngest notch.
        # Trace the actual crest instead of a chord across the cuts.
        trace = []
        for span in CUT.spans(lod):
            p, h = CUT.point(span, 0., 1.)
            if -6.23 < p.real < -5.56:
                trace.append((p-ORIGIN, h-.004))
        seam(mesh, trace, .012, 2.8)


@dataclass(frozen=True)
class Spall:
    center: complex
    axis: complex
    width: float
    height: float

    def grow(self, mesh, lod):
        if self.height < (0., .045, .081)[lod]:
            return
        # A detached chip settles at a shallower angle than the bank.
        # Keep its slanted upper cleavage planar even on the steep grade.
        p, a = self.center, self.axis
        b = 1j*a*self.width/abs(a)
        slope = .38*(grade(p+a)-grade(p-a))+.31*self.height
        fall = .37*(grade(p+b)-grade(p-b))-.17*self.height
        phase = p.real*12.7+p.imag
        nick = .26*sin(phase)
        plan = ((-1., -.28), (-.54+nick, .66), (.14+nick, 1.),
                (1., .33+nick), (.61, -.75), (-.51+nick, -.89))
        if lod:
            plan = plan[0], plan[2], plan[3], plan[4]
        face, base = [], []
        for x, z in plan:
            q = p+x*a+z*b
            face.append(vertex(q, grade(p)+self.height+slope*x+fall*z))
            base.append(vertex(q, grade(q)-.084))
        facet(mesh, face, .36*sin(phase), .3)
        for i, tip in enumerate(face):
            facet(mesh, (face[i-1], base[i-1], base[i], tip), .41*cos(phase), .24)


# Centimetres from a chip's centre to its long and short edges, then
# rise above the drift. Fall lines fork below the two largest breaks.
CHIPS = (
    (-8.326-21.015j, 13-7j, 7, 8), (-8.133-20.931j, 9-5j, 6, 6),
    (-7.947-21.166j, 19-4j, 10, 11), (-7.622-21.254j, 11+1j, 6, 7),
    (-6.577-21.26j, 14+6j, 7, 8), (-6.402-21.102j, 6+8j, 5, 5),
    (-5.693-21.507j, 23-8j, 11, 12), (-5.328-21.425j, 16+4j, 6, 7),
    (-5.257-21.288j, 6+3j, 3, 4), (-4.889-21.636j, 11-2j, 7, 8),
    (-8.256-19.262j, 14+5j, 6, 7), (-8.382-19.137j, 6+4j, 4, 5),
    (-7.311-19.642j, 9-8j, 6, 6), (-7.088-19.679j, 16-9j, 8, 9),
    (-6.624-19.992j, 13-4j, 8, 9), (-6.273-19.568j, 21+4j, 9, 11),
    (-6.055-19.387j, 9+5j, 5, 6), (-6.189-19.295j, 6-2j, 4, 4),
    (-5.302-20.179j, 14-7j, 7, 8), (-5.121-20.098j, 6-3j, 4, 4),
    (-4.801-20.431j, 7-13j, 10, 9), (-4.594-20.358j, 10+2j, 4, 5),
    (-4.293-20.538j, 17-11j, 6, 8), (-3.762-20.781j, 12+7j, 8, 6),
    (-7.124-18.781j, 9-4j, 7, 6), (-5.872-18.723j, 14-2j, 5, 5),
    (-5.242-18.693j, 8+3j, 4, 4), (-4.872-18.854j, 11-4j, 7, 7),
    (-6.203-13.681j, 7+2j, 4, 3), (-6.056-13.659j, 4-2j, 2, 2),
    (-5.747-13.472j, 6+4j, 3, 3), (-5.604-13.403j, 4+1j, 2, 2),
    (-5.378-13.798j, 6+2j, 4, 3), (-5.287-13.641j, 3+4j, 2, 2),
    (-4.806-13.908j, 7-2j, 4, 3), (-4.549-13.875j, 5-1j, 3, 2),
    (-4.324-13.573j, 5+3j, 3, 2), (-4.143-13.655j, 6-2j, 2, 2),
)


def groups():
    top = ((-1., -1.), (-.71, .14), (-.44, .68), (-.32, .59), (0., 1.))
    face = ((0., 1.), (.137, .83), (.105, .61), (.29, .21), (.648, .16), (1., -1.))
    dry = [Face(band, top) for band in COURSES]
    dry.extend(Spall(p, a*.01, w*.01, h*.01) for p, a, w, h in CHIPS)
    yield 'strand_drift', ORIGIN.real, ORIGIN.imag, dry
    yield 'strand_cut', ORIGIN.real, ORIGIN.imag, [Face(band, face) for band in COURSES]


def inclusions(name, x, z):
    if name == 'strand_cut':
        yield Break()


def grow(surface, shape, lod):
    shape.grow(surface, lod)


def check_position(group, x, y, z):
    p = complex(group.x+x, group.z+z)
    if p.imag > -15:
        assert -6.4 < p.real < -3.8 and -14.25 < p.imag < -13.1
        assert -.09 < y-grade(p) < .056
    else:
        assert -9. < p.real < -3. and -22.5 < p.imag < -18.5
        assert -.09 < y-grade(p) < .24
