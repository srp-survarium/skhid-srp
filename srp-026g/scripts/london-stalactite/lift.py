"""The broken west lift, from the upstairs carpet down into the garage."""
from dataclasses import dataclass
from math import cos, hypot, sin, tau
from random import Random
import struct

import bcw
import lamina
from blackout import PORTS
from garage import ROOT, SCHOOL

# X is along the threshold. D is positive into the car. Heights are absolute.
X, Z = -4.383, .856
ANGLE = .1245
C, S = cos(ANGLE), sin(ANGLE)
SILL, HEAD = 14.058963, 16.275
BASE = 'models/ported/{}/level/09/the_gherkin/gherkin_floor_'
DOOR = '02.model/render/the_door/'
FAR = '02.model/render/lod1_gherkin/'
CARPET = '01.model/render/carpeting_garbage01_vc/'
MESH = 'converted_model'
PROPS = 'export_properties'


def local(x, y, z):
    return C*(x-X) + S*(z-Z), y, C*(z-Z) - S*(x-X)


def world(u, y, d):
    return X + C*u - S*d, y, Z + S*u + C*d


def probe_edit(port):
    # Between the parking probe and the landing, the old sealed void took
    # its light from the street. Follow the steel lining with a narrow box.
    # The donor already uses the local weather and the unlit garage values.
    folder = 'environment_and_lights/probes/'
    if port == 'v044a':
        folder += 'processed/garage/'
    return dict(like=dict(full_name=folder+'garage(9)'),
                values=dict(name='lift_well', full_name=folder+'lift_well',
                            position=world(0., 9.32, 1.046), scale=(.766, 4.712, 1.127),
                            rotation=(0., -ANGLE, 0.), probe_side_width=.086))


def decode(raw, stride):
    tag, size, count = struct.unpack_from('<III', raw)
    assert tag == 3 and size == 4 + stride*count
    tag, length, indices = struct.unpack_from('<III', raw, size+8)
    assert tag == 4 and length == 4 + 2*indices and len(raw) == size+length+16
    vertices = [raw[i:i+stride] for i in range(12, size+8, stride)]
    return vertices, list(struct.iter_unpack('<3H', raw[size+20:]))


def encode(vertices, faces):
    return (struct.pack('<III', 3, 4+len(vertices)*len(vertices[0]), len(vertices))
            + b''.join(vertices) + struct.pack('<III', 4, 4+6*len(faces), 3*len(faces))
            + b''.join(struct.pack('<3H', *f) for f in faces))


def point(vertex):
    return local(*struct.unpack_from('<3f', vertex))


def shifted(vertex, side):
    # The left leaf stuck near the sill. The right slid further under
    # pressure at the top. Keep the bent metal lips and their painted UVs.
    x, y, d = point(vertex)
    h = (y-SILL)/(HEAD-SILL)
    travel = -.266 + .115*h if side < 0 else .222 + .137*h
    return struct.pack('<3f', *world(x+travel, y, d)) + vertex[12:]


def panels(faces, start=1244):
    # A door is made of twelve disconnected strips, six per leaf. The
    # last two inner seams touch, so welding coincident edges joins them.
    chosen = set(range(start, start+118))
    triangles = [set(f) for f in faces if chosen.intersection(f)]
    assert len(triangles) == 94 and set.union(*triangles) == chosen
    strips = []
    while chosen:
        strip = {min(chosen)}
        previous = 0
        while len(strip) > previous:
            previous = len(strip)
            for tri in triangles:
                if strip.intersection(tri):
                    strip.update(tri)
        strips.append(strip)
        chosen -= strip
    assert len(strips) == 12
    left = set.union(*(strips[i] for i in (0, 3, 4, 5, 10, 11)))
    right = set.union(*(strips[i] for i in (1, 2, 6, 7, 8, 9)))
    assert len(left) == len(right) == 59
    return left, right


def open_doors(vertices, faces):
    for side, leaf in zip((-1, 1), panels(faces), strict=True):
        for index in leaf:
            x, y, d = point(vertices[index])
            assert -.022 < side*x < .56 and 14.05 < y < 16.28 and -.016 < d < .091
            vertices[index] = shifted(vertices[index], side)


def split_billboard(vertices, faces):
    # LOD1 bakes both leaves into a single rectangle. Split that rectangle
    # at its texture midpoint and slide both halves to match the near mesh.
    a, b, c, d = range(4293, 4297)
    assert (a, b, c) in faces and (b, d, c) in faces
    assert sum(bool(set(f).intersection((a, b, c, d))) for f in faces) == 2
    i = len(vertices)
    for side in (-1, 1):
        for p, q in ((a, c), (b, d)):
            data = bytearray(vertices[p])
            for fmt, offset in (('<3f', 0), ('<2e', 24)):
                lo, hi = (struct.unpack_from(fmt, vertices[k], offset) for k in (p, q))
                struct.pack_into(fmt, data, offset, *((u+v)/2 for u, v in zip(lo, hi)))
            vertices.append(shifted(data, side))
    for k in (a, b, c, d):
        vertices[k] = shifted(vertices[k], 1 if k in (a, b) else -1)
    faces[faces.index((a, b, c))] = (a, b, i+2)
    faces[faces.index((b, d, c))] = (b, i+3, i+2)
    faces.extend(((i, i+1, c), (i+1, d, c)))


def cut_carpet(vertices, faces):
    # The donor carpeting spans the void, including the space behind the
    # closed doors. All four inside corners lie within this one triangle.
    a, b, c = 11, 12, 5
    k = faces.index((a, b, c))
    donor = [vertices[j] for j in (a, b, c)]
    (ax, _, az), (bx, _, bz), (cx, _, cz) = map(point, donor)
    det = (bx-ax)*(cz-az) - (bz-az)*(cx-ax)
    assert det < 0
    i, j, m, n = range(len(vertices), len(vertices)+4)
    for x, z in ((.58, .08), (-.58, .08), (-.58, 2.01), (.58, 2.01)):
        s = ((x-ax)*(cz-az) - (z-az)*(cx-ax))/det
        t = ((bx-ax)*(z-az) - (bz-az)*(x-ax))/det
        weights = (1-s-t, s, t)
        assert min(weights) > 0
        # Interpolate the tangent frame, vertex paint and carpet coordinates.
        data = bytearray(struct.pack('<3f', *world(x, SILL, z)))
        data.extend(round(sum(w*v[h] for w, v in zip(weights, donor))) for h in range(12, 32))
        uv = [struct.unpack_from('<2e', v, 24) for v in donor]
        struct.pack_into('<2e', data, 24, *(sum(w*p[h] for w, p in zip(weights, uv)) for h in (0, 1)))
        vertices.append(bytes(data))
    faces[k:k+1] = [(a, b, j), (a, j, i), (b, c, m), (b, m, j),
                    (c, a, n), (a, i, n), (c, n, m)]


def sources(packs):
    for port, pack in PORTS.items():
        for suffix, stride, edit in ((DOOR, 28, open_doors), (FAR, 28, split_billboard),
                                     (CARPET, 32, cut_carpet)):
            folder = BASE.format(port) + suffix
            yield folder, packs / pack / 'files' / folder, stride, edit


def build_files(stock, packs):
    files = {}
    for folder, source, stride, edit in sources(packs):
        vertices, faces = decode((source / MESH).read_bytes(), stride)
        edit(vertices, faces)
        files[folder + MESH] = encode(vertices, faces)
        if edit != open_doors:
            props = bcw.load(source / PROPS)
            props['source'].update(vertices=len(vertices), indices=3*len(faces), primitives=len(faces))
            files[folder + PROPS] = bcw.dump(props)
    return files


def relative(u, y, d):
    return C*u-S*d, y, S*u+C*d


@dataclass(frozen=True)
class Wall:
    # Centre and half-span along one face of the well, in threshold axes.
    u: float
    d: float
    du: float
    dd: float
    top: float
    base: float

    def grow(self, surface, lod):
        # A continuous fluted lining keeps oblique views inside the shaft.
        # Return the sheet along the back so it reads solid from below too.
        count = (18, 12, 6)[lod]
        steps = (10, 7, 4)[lod]
        rings = []
        profile = [(j/steps, 1.) for j in range(steps+1)]
        for t, _ in profile:
            ring = []
            y = self.top + (self.base-self.top)*t
            for side in (-1, 1):
                for i in range(count+1):
                    q = side*(1-2*i/count)
                    ripple = .031*sin(13*q+t+self.u) + .014*sin(22*q-2*t+self.d)
                    width = side*(.084 + ripple + .01*sin(32*t+q))
                    ring.append(relative(self.u+q*self.du-width*self.dd, y,
                                         self.d+q*self.dd+width*self.du))
            rings.append(ring)
        # A long return is over four metres around. Match the spacing
        # of the vertical strata and bring the grain back to the seam.
        height = self.top-self.base
        turns = round(4*hypot(self.du, self.dd)/1.50)
        surface.rings(rings, [(t*max(1., height/3.2), r) for t, r in profile],
                      self.u, .46, height, turns=turns)
        # The player looks straight down onto the sill. Give this cut
        # its own normal and grain. Using the sides' vertices pulls half
        # a tile of strata across a narrow ledge and pinches the far end.
        start = len(surface.points)
        for p in rings[0]:
            surface.vertex(p, (0, 1, 0), (1, 0, 0), (0, 0, -1), (p[0], -p[2]))
        for i in range(count):
            a = start+i
            b = start+2*count+1-i
            surface.indices.extend((a, b, a+1, b, b-1, a+1))


@dataclass(frozen=True)
class Flute:
    u: float
    d: float
    y: float
    length: float
    radius: float
    phase: float
    sweep: complex = 0j
    toe: complex = 0j

    def grow(self, surface, lod):
        if self.radius < (0., .019, .042)[lod]:
            return
        profile = ((0., 1.), (.09, .90), (.24, .71), (.55, .50),
                   (.82, .34), (.96, .18), (1., .055))
        if self.radius < .035:
            # Fine soda straws have almost parallel sides right to the tip.
            profile = ((0., 1.), (.22, .72), (.79, .58), (1., .21))
        if lod:
            profile = (*profile[:-1:lod+1], profile[-1])
        sides = (12, 8, 6)[lod] if self.radius >= .06 else (6, 5, 4)[lod]
        rings = []
        for t, factor in profile:
            ring = []
            for j in range(sides):
                a = (1 if self.length > 0 else -1)*tau*j/sides
                rib = 1+.17*sin(a*4+self.phase)+.09*sin(2*a+5*t+self.phase)
                r = self.radius*factor*rib
                u = self.u+r*cos(a)+.11*self.radius*sin(self.phase+2*t)*t
                d = self.d+r*sin(a)+.12*self.radius*cos(self.phase)*t
                y = self.y-t*self.length
                # The older spires are rooted in the banks of the channel.
                # Keep the new polished cut open as far as the concrete lip.
                foot = self.toe*max(0., 1-abs(y-self.y)/4.99)
                u += foot.real
                d += foot.imag
                ring.append(relative(u+t*self.sweep.real, y, d+t*self.sweep.imag))
            rings.append(ring)
        surface.rings(rings, [(t*max(1., abs(self.length)/3.), r) for t, r in profile],
                      self.phase, self.radius, self.length, tip_normal=-1 if self.length > 0 else 1)


@dataclass(frozen=True)
class Shelf:
    """A low, scalloped rim of calcite sediment around the seep."""
    u: float
    d: float
    y: float
    width: float
    depth: float
    height: float
    phase: float

    def rim(self, step, lod):
        t, f = step
        sides = (24, 16, 10)[lod]
        ring = []
        for i in range(sides):
            a = -tau*i/sides
            rim = f*(1+.11*sin(5*a+self.phase)+.07*cos(9*a-self.phase))
            ripple = .066*sin(a*3+self.phase+t)
            ring.append(relative(self.u+self.width*rim*cos(a), self.y+self.height*(t+ripple),
                                 self.d+self.depth*rim*sin(a)))
        return ring

    def profile(self, lod):
        steps = ((0., .86), (.34, 1.), (.68, .93), (.87, .78), (1., .50))
        return steps[::2] if lod else steps

    def grow(self, surface, lod):
        profile = self.profile(lod)
        rings = [self.rim(step, lod) for step in profile]
        surface.rings(rings, profile, self.phase, self.width, self.height, shelf=True)


class Ledge(Shelf):
    # A thin lip formed at one water level. A second, smaller rise left
    # the old lip standing proud of a sunken channel on top.
    LIP = (.88, .89)
    CREST = (.99, .61)

    def profile(self, lod):
        profile = ((0., .86), (.34, 1.), (.63, .85), (.77, .92), self.LIP,
                   (.79, .78), (.83, .67), self.CREST, (1., .39))
        if lod == 0:
            return profile
        if lod == 1:
            return tuple(profile[i] for i in (0, 1, 2, 4, 5, 7, 8))
        return tuple(profile[i] for i in (0, 1, 4, 7, 8))


@dataclass(frozen=True)
class SaltLine:
    ledge: Ledge
    level: tuple[float, float]
    start: float
    end: float
    radius: float

    def grow(self, mesh, lod):
        # Follow actual edges at each LOD. Break the line on the exposed
        # flank where the falling drops have eroded the outermost layer.
        ring = self.ledge.rim(self.level, lod)
        n = len(ring)
        start, end = self.start*n, self.end*n
        stops = [start, *range(int(start)+1, int(end)+1)]
        if end-stops[-1] > .01:
            stops.append(end)
        trace = []
        for step in stops:
            i = int(step)
            a, b = ring[i%n], ring[(i+1)%n]
            x, y, z = (p+(q-p)*(step-i) for p, q in zip(a, b, strict=True))
            trace.append((complex(x, z), y))
        lamina.seam(mesh, trace, self.radius, self.ledge.phase)


@dataclass(frozen=True)
class Bank:
    """Receding shelves on the two sides of a deep vertical fracture."""
    side: int
    y: float
    breadth: float
    depth: float
    seed: float

    def edge(self, t):
        x = self.side*(.112 + .42*t + .036*sin(5*t+self.seed))
        y = self.y + self.breadth*(.23 - .62*t*t + .09*cos(11*t+self.seed))
        z = 1.99 - self.depth*(.74 + .14*cos(4*t+self.seed) + .11*cos(16*t))*sin(t*3.14)**.47
        return x, y, z

    def grow(self, mesh, lod):
        # A long skirt descends into the tier below. Overhang the back
        # of the well but keep the deep central sight line unobstructed.
        n = (19, 13, 7)[lod]
        profile = [(0., .05), (.31, .49), (.41, .98), (.47, 1.), (.62, .68), (1., .09)]
        if lod:
            profile = (profile[0], profile[2], profile[4], profile[-1])
        rings = []
        for t, f in profile:
            ring = []
            for face in (-1, 1):
                for i in range(n+1):
                    s = i/n if self.side*face == -1 else 1-i/n
                    x, y, z = self.edge(s)
                    d = 2.094 if face == 1 else 1.978+f*(z-1.978)
                    ring.append(relative(x, y+(.45-t)*self.breadth, d))
            rings.append(ring)
        mesh.rings(rings, profile, self.seed, .21, self.breadth)


@dataclass(frozen=True)
class WetEdge:
    bank: Bank
    start: float
    stop: float
    width: float

    def grow(self, mesh, lod):
        n = (13, 8, 4)[lod]
        trace = []
        for i in range(n+1):
            x, y, d = self.bank.edge(self.start + (self.stop-self.start)*i/n)
            a, h, b = relative(x, y, d)
            trace.append((complex(a, b), h))
        lamina.seam(mesh, trace, self.width, self.bank.seed)


def banks():
    rng = Random('levels in the well')
    for row in range(13):
        side = 1 if row%2 == 0 else -1
        yield Bank(side, 8.11+row*.635, rng.uniform(1.09, 1.77),
                   rng.uniform(.14, .36), rng.random()*tau)


LEDGES = ((1, 13.50, .79), (-1, 12.85, 1.42), (1, 11.21, 1.23),
          (-1, 10.37, 1.09), (1, 8.86, 1.43))


def ledges():
    for sign, y, d in LEDGES:
        yield Ledge(sign*.53, d, y, .37, .49, .136, y)


def frost():
    # A fringe of aragonite grows into the rising current. Each fan
    # emerges from a small patch *inside* the solid shelf. Its longest
    # crystals turn back over the drop. Keep the centre of the well open.
    rng = Random('frost on the lift landings')
    for row, (side, y, d) in enumerate(LEDGES):
        for j in range(3 if row < 2 else 2):
            drift = (-.156, .088, .216)[j] + rng.uniform(-.041, .03)
            reach = (.287, .182, .101)[j] * rng.uniform(.72, 1.17)
            u = side*((.313, .435, .332)[j]+.22*abs(drift))
            count = (13, 9, 6)[j]
            for i in range(count):
                t = 2*i/(count-1)-1
                a = t+rng.uniform(-.12, .12)
                length = .088 + reach*rng.uniform(.57, 1.11)*(1-.59*t*t)
                radius = rng.uniform(.008, .016) + .043*length
                sweep = complex(-side*length*rng.uniform(.24, .54), a*length*.72)
                needle = Flute(u+rng.uniform(-.041, .039), d+drift+t*.039, y+.068,
                               -length, radius, rng.random()*tau, sweep)
                yield needle, (i == count//2-1 or (i in (2, 9) and j == 0))


@dataclass(frozen=True)
class Drain:
    """The wall narrows into a polished chute through the old concrete.

    At the bottom the drip has piled up against the back wall and built
    a sloping apron into the garage. It ends just below the floor.
    """

    @staticmethod
    def corners(y):
        # Clockwise from the near left, viewed from above. The collar has
        # clearance inside all four edges of the cut in both deck meshes.
        if y >= 4.82:
            t = min(1., (y-4.82)/5.17)**1.25
            return ((-.058-.581*t, .138-.083*t), (-.058-.581*t, .575+1.50*t),
                    (.494+.135*t, .91+1.165*t), (.494+.135*t, .138-.083*t))
        t = min(1., max(0., (4.675-y)/1.82))
        # A neck just above the lintel guides a falling object between
        # the two leaves. Below it the shoulders fan out onto the floor.
        q = min(1., max(0., (2.91-y)/1.67))
        left, right = -.058-.207*t-.31*q, .494-.196*t+.24*q
        return ((left, .138-.036*t), (left, .575-.09*t-.19*q),
                (right, .91-.09*t+.087*q), (right, .138-.036*t))

    def grow(self, mesh, lod):
        w = (14, 8, 4)[lod]
        # Water cuts a continuous, deepening runnel down each side.
        # Taper the grooves out at the corners and at the concrete return.
        levels = (9.99, 9.41, 8.73, 7.61, 6.37, 5.47, 4.96, 4.82, 4.675,
                  4.24, 3.74, 3.23, 2.92, 2.834, 2.35, 1.65, 1.03, .551)
        for k in range(4):
            rows = []
            for y in levels[:13] if k == 3 else levels:
                corners = self.corners(y)
                u0, d0 = corners[k]
                du, dd = (c-b for b, c in zip(corners[k], corners[(k+1)%4]))
                row = []
                for i in range(w+1):
                    q = i/w
                    ridges = sin(41*q+k+sin(y)*.49) + .28*cos(72*q+.43*y)
                    ridge = .004*min(1., abs(y-4.75))*sin(q*tau*.5)*ridges
                    # The hanging folds are deepest behind the parted doors.
                    # Run them out before the tight neck through the deck.
                    if k == 1 and y < 3.74:
                        high = max(0., 1.-abs(y-2.58)/1.16)
                        pleat = sin(17*q+.84*sin(2.4*y))+.47*cos(43*q+y)
                        ridge += .035*high*sin(q*tau*.5)*(1.57+pleat)
                    p = relative(u0+q*du+ridge*dd, y, d0+q*dd-ridge*du)
                    row.append((p, (q*.79+.242*k, (9.99-y)*.68)))
                rows.append(row)
            mesh.sheet(rows)

        # The apron is continuous in the path of a drop. Leave the sharp
        # scales on its dry margins, where they catch the light from above.
        across = (32, 18, 10)[lod]
        rows = []
        for j in range(w+1):
            t = j/w
            row = []
            for i in range(across+1):
                u, y, d = self.apron(i/across, t)
                # Follow the slope. A projection in D stretches the rock
                # grain into long stripes on the nearly vertical part.
                row.append((relative(u, y, d), (u*.94, (.96-y)*.77+.28*t)))
            rows.append(row)
        mesh.sheet(rows)

    @classmethod
    def apron(cls, q, t):
        d = .805-1.02*t
        u = (.62-.38*max(0., 1.-(d+.215)/.318))*(q*2-1)
        return u, cls.height(u, d), d

    @staticmethod
    def height(u, d):
        # A smooth runnel down the centre. Smaller fluted ribs grow
        # together into the shoulders where the water cannot reach.
        wet = min(1., max(0., (d+.215)*2.45))
        bank = min(1., max(0., (abs(u-.02)-.094)*8))
        shoulder = min(.184, max(0., abs(u-.02)-.10))
        ribs = .5+.5*cos(62*u+sin(7*d+2*u)+.43*sin(19*d))
        return (.54+1.2*(d+.167)+1.9*(d+.167)**2 + .006*sin(21*u+2*d)
                + wet*(1.55*(u-.02)**2+12*shoulder**2+bank*(.032+.049*ribs*ribs)))


@dataclass(frozen=True)
class Fissure:
    """Broken threads of light on the two banks of the polished bend."""
    steps: tuple[tuple[int, int], ...]
    width: float

    def grow(self, mesh, lod):
        # Follow actual edges of the near apron. In the distance these
        # narrow cracks disappear into the shading of the wet surface.
        if lod:
            return
        trace = []
        for i, j in self.steps:
            x, y, z = relative(*Drain.apron(i/32, j/14))
            trace.append((complex(x, z), y))
        lamina.seam(mesh, trace, self.width, self.steps[0][1])


def lips():
    # Two stages of the same mouth. The older lobe is crowded up
    # against the left leaf. The thin right bank still carries the light.
    for u, d, length, radius, phase in (
            (-.208, .048, .91, .093, 2.67), (-.148, .023, .34, .042, 3.2),
            (-.187, .003, .63, .027, 1.36), (-.227, -.032, .31, .035, .54),
            (-.124, .041, .17, .013, .24), (-.169, .005, .42, .022, 1.2)):
        yield Flute(u, d, 2.966, length, radius, phase, complex(-.024, -.055)), False
    for u, d, height, radius, phase, lit in (
            (.291, .15, .41, .079, 4.2, False), (.238, .153, .23, .037, .7, False),
            (.255, .134, .31, .023, 1.3, True), (.266, .092, .167, .046, 2.4, False),
            (.239, .083, .148, .015, 1.6, True), (.254, .055, .106, .016, .6, False),
            (-.246, .021, .24, .056, 1.7, False), (-.201, .048, .155, .024, 1.8, False),
            (-.192, .032, .078, .013, .2, True)):
        yield Flute(u, d, Drain.height(u, d)-.081, -height, radius, phase), lit


def outfall():
    # The left-hand return spreads along the low side of the torn slab.
    # A thin fringe over the inner face of the other jamb draws the eye up.
    rng = Random('iron in the quarantine room')
    yield Drain()
    yield from (needle for needle, lit in lips() if not lit)
    for u, d, length, radius in ((-.328, .144, -.93, .17), (.457, .244, -.54, .126),
                                 (-.463, .064, -.57, .116), (-.515, .142, -1.32, .109)):
        yield Flute(u, d, .561, length, radius, rng.random()*tau)
        for i in range(7):
            a = tau*rng.random()
            yield Flute(u+radius*.93*cos(a), d+radius*.87*sin(a), .557,
                        length*rng.uniform(.25, .75), radius*rng.uniform(.23, .52), a)
    for i in range(28):
        u = rng.uniform(-.478, .49)
        y = 2.967
        yield Flute(u, rng.uniform(-.115, .052), y,
                    rng.uniform(.072, .203)+.362*max(0., 1-abs(u-.328)*8),
                    rng.uniform(.014, .042), i*.485)
    for i in range(6):
        yield Shelf(-.39-i*.049, -.064-i*.028, .552, .165-i*.008,
                    .14+i*.018, .112-i*.011, .9*i)


def outfall_lights():
    # Incandescent seams emerge from the return and vanish behind a leaf.
    yield from (needle for needle, lit in lips() if lit)
    yield Fissure(((23, 4), (22, 5), (21, 5), (20, 6), (19, 6)), .014)
    yield Fissure(((22, 6), (21, 7), (21, 8), (20, 8)), .008)
    yield Fissure(((11, 6), (12, 6), (12, 7), (13, 7)), .009)
    yield Fissure(((10, 9), (11, 9), (12, 9), (12, 10), (11, 11)), .013)
    for i in range(4):
        yield Flute(-.33+i*.009, .059-i*.021, .568,
                    -.761+.064*i, .023-i*.0021, .32+i*.41)
    for i in range(6):
        yield Flute(.249+i*.026, .089, 2.954, .223+.18*sin(i*.58),
                    .017+.004*cos(i), .28*i)


def groups():
    # The ripped sill and the lintel are one continuous front wall.
    shapes = [
        Wall(-.61, 1.04, 0., 1.045, 17.14, 4.745),
        Wall(.61, 1.04, 0., 1.045, 17.14, 4.745),
        Wall(0., 2.04, .66, 0., 17.14, 4.745),
        Wall(0., .046, .66, 0., SILL+.003, 2.906),
        Wall(0., .046, .66, 0., 17.14, HEAD-.015),
    ]
    shapes.extend(outfall())
    rng = Random('frozen lift')

    def flute(u, d, y, length, radius, toe=0j):
        shapes.append(Flute(u, d, y, length, radius, rng.random()*tau, toe=toe))

    shapes.extend(banks())
    # Leave an off-centre slot through the raised columns. The observer
    # should see the submerged terraces several metres beneath the sill.
    for u, d, high, radius, toe in ((-.23, .29, 15.58, .38, -.215+.062j),
                                   (-.41, 1.20, 13.16, .40, 0j),
                                   (.43, .69, 12.63, .33, .114+.348j),
                                   (.31, 1.68, 11.31, .45, 0j)):
        flute(u, d, 4.745, 4.745-high, radius, toe)
        for _ in range(7):
            angle = rng.random()*tau
            flute(u+.34*radius*cos(angle), d+.34*radius*sin(angle), 4.745,
                  4.745-high+rng.uniform(.09, 2.3), .32*radius, toe)
    # Pairs of ledges descending on opposite walls. The broken undersides
    # carry straws so each step reads in silhouette against the one below.
    for ledge, (sign, y, d) in zip(ledges(), LEDGES, strict=True):
        shapes.append(ledge)
        for i in range(9):
            u = sign*(.302+.16*rng.random())
            flute(u, d+rng.uniform(-.151, .151), y+.071, rng.uniform(.26, 1.), rng.uniform(.024, .061))
    # A missing strip of the hanging curtain silhouettes two sets of
    # teeth at different distances into the dark, behind the bent metal.
    for u, d, reach, width in ((.32, .43, 2.49, .16), (-.26, 1.43, 3.46, .22),
                               (.39, 1.48, 3.78, .29), (.05, 1.78, 1.26, .21)):
        flute(u, d, 17.14, reach, width)
        for i in range(9):
            a = tau*rng.random()
            flute(u+.68*width*cos(a), d+width*sin(a), 17.14,
                  reach*rng.uniform(.4, 1.15), width*rng.uniform(.11, .38))

    # Seep emerges on the left, steps down the threshold, then fans out
    # towards the skirting as paper-thin lips pressed into the carpet.
    for i, (u, d, w, depth, h) in enumerate((
            (-.45, -.31, .33, .239, .048), (-.295, -.24, .33, .268, .073),
            (-.26, -.184, .281, .213, .115), (-.19, -.087, .19, .23, .163),
            (-.59, -.402, .212, .128, .039), (-.687, -.482, .14, .106, .023),
            (-.127, -.41, .168, .083, .033), (.32, -.05, .193, .189, .058))):
        shapes.append(Shelf(u, d, SILL-.008, w, depth, h, i*.7))

    # The ceiling break is strongest at the right jamb. A few finer
    # straws mark the far left corner. Preserve the line of sight down.
    for i in range(43):
        u = rng.uniform(-.49, .49)
        reach = .072+.61*max(0., 1-abs(u-.29)*2.9)+.25*max(0., -u*3-.55)
        flute(u, rng.uniform(-.20, .04), 16.293, rng.uniform(.31, 1.28)*reach,
              rng.uniform(.014, .062))
    for i in range(42):
        u = rng.uniform(-.51, -.085) if i < 32 else rng.uniform(.216, .5)
        height = .127 + .82*max(0., 1-abs(u+.202)*4)
        flute(u, rng.uniform(-.222, .042), SILL-.008, -height*rng.uniform(.29, 1.),
              rng.uniform(.019, .081))
    for i in range(11):
        flute(rng.uniform(-.46, -.09), rng.uniform(-.42, -.27), SILL-.008,
              rng.uniform(-.217, -.066), rng.uniform(.025, .058))
    # Only a pale fringe over the next closed pair, where the seep stops.
    for i in range(23):
        u = rng.uniform(-2.87, -2.29)
        flute(u, rng.uniform(-.18, -.03), 16.287, rng.uniform(.038, .19), rng.uniform(.012, .04))
    shapes.extend(needle for needle, lit in frost() if not lit)
    yield 'lift_breach', X, Z, shapes


def grow(surface, shape, lod):
    shape.grow(surface, lod)


def glints():
    yield from outfall_lights()
    yield from (needle for needle, lit in frost() if lit)
    for i, ledge in enumerate(ledges()):
        mid = (.5 if ledge.u > 0 else 1.) + .037*sin(ledge.phase)
        yield SaltLine(ledge, Ledge.LIP, mid-.22, mid-.039, .015)
        yield SaltLine(ledge, Ledge.LIP, mid+.024, mid+.13, .009)
        if i < 3:
            yield SaltLine(ledge, Ledge.CREST, mid-.086, mid+.159, .011)
    # Follow the east face of the first column. Draw the upper flecks
    # inward where even its coarsest silhouette narrows to a point.
    for i in range(10):
        y = 8.6+.64*i+.07*sin(2*i)
        u = .004-.0195*i-.011*max(0, i-5)
        yield Flute(u, .23, y, -.50-.14*cos(i), .036, i*.7)
    # Old flood levels show deep in the fissure. The shorter traces
    # above the sill are the first signs of the same growth upstairs.
    rng = Random('lift water lines')
    for i, bank in enumerate(banks()):
        offset = rng.uniform(.03, .41)
        yield WetEdge(bank, offset, offset+rng.uniform(.25, .48), .023 if i < 9 else .012)
        if i < 9:
            yield WetEdge(bank, .727, .915, .009)


def objects(stock, packs):
    school = bcw.load(stock/SCHOOL)['client_objects']
    light = next(o for o in school if o['full_name'].startswith('environment_and_lights/ambient/stalactite_zone/'))
    for name, pos, radius, intensity in (
            ('lift_depth', world(.135, 10.85, 1.40), 3.42, 3.17),
            ('lift_seep', world(-.119, 14.42, .65), .61, 1.30)):
        yield dict(light, name=name, full_name=ROOT+name, position=pos,
                   color=0xffffd55a-2**32, intensity=intensity, radius=radius, affect_specular=True)


def check_position(group, x, y, z):
    u, _, d = local(x+group.x, y, z+group.z)
    if u < -1:
        assert -3. < u < -2.2 and -.24 < d < .04 and 16.08 < y < 16.3
    else:
        assert -1. < u < 1. and -.69 < d < 2.22 and .46 < y < 17.15, (u, y, d)
        if y < 4.705:
            assert -.86 < u < .73 and -.51 < d < 1.09, (u, y, d)
        elif y < 13.95:
            assert d > -.2


def check_gap(vertices, left, right):
    # The opening reaches the sill and widens as the right leaf leans.
    # Both LODs must remain too narrow for a player to enter.
    for y, start, end in ((SILL, -.267, .218), (HEAD, -.152, .358)):
        l = max(u for u, h, _ in (point(vertices[i]) for i in left) if abs(h-y) < .005)
        r = min(u for u, h, _ in (point(vertices[i]) for i in right) if abs(h-y) < .005)
        assert abs(l-start) < .005 and abs(r-end) < .005


def check_files(packs, files):
    """Both ports have the same vertices but use different triangle ordering."""
    for folder, source, stride, edit in sources(packs):
        old, before = decode((source / MESH).read_bytes(), stride)
        new, after = decode(files[folder + MESH], stride)
        assert all(max(tri) < len(new) for tri in after)
        changed = {i for i in range(len(old)) if old[i] != new[i]}
        assert all(old[i][12:] == new[i][12:] for i in changed)
        if edit == open_doors:
            left, right = panels(before)
            assert before == after and len(old) == len(new) and changed == left | right
            check_gap(new, left, right)
        else:
            assert len(new) == len(old)+4
            if edit == split_billboard:
                assert changed == set(range(4293, 4297))
                assert len(after) == len(before)+2
                assert all(a == b for a, b in zip(before, after) if not changed.intersection(a))
                check_gap(new, (-4, -3), (-2, -1))
            else:
                assert not changed and len(after) == len(before)+6
                k = before.index((11, 12, 5))
                assert before[:k] == after[:k] and before[k+1:] == after[k+7:]

                def area(tri):
                    (a, _, b), (c, _, d), (e, _, f) = (point(new[j]) for j in tri)
                    return ((d-b)*(e-a) - (c-a)*(f-b))*.5

                triangles = [area(tri) for tri in after[k:k+7]]
                assert min(triangles) > 0
                assert abs(area(before[k])-sum(triangles)-1.16*1.93) < 1e-5
            props = bcw.load(source/PROPS)
            props['source'].update(vertices=len(new), indices=3*len(after), primitives=len(after))
            assert bcw.loads(files[folder + PROPS]) == props
