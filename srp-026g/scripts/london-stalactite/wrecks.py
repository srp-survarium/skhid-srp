"""Brittle calcite along steel seams and empty window frames in both London garages."""
from dataclasses import dataclass
from math import cos, dist, hypot, pi, sin, tau
from random import Random

from survivors import check_props
from tea import COUNTER


@dataclass(frozen=True)
class Car:
    name: str
    shell: str
    x: float
    y: float
    z: float
    angles: tuple[float, float, float]

    @property
    def down(self):
        return tuple(-self.direction(*v)[1] for v in (X, (0., 1., 0.), Z))

    def point(self, x, y, z):
        x, y, z = self.direction(x, y, z)
        return x, y+self.y, z

    def direction(self, x, y, z):
        # Ford's long axis is X. Profiles below include the instance scale
        # of 1.12. Pitch and roll matter on the shoulders of the sand drifts.
        a, b, c = self.angles
        y, z = y*cos(a) + z*sin(a), z*cos(a) - y*sin(a)
        x, z = x*cos(b) - z*sin(b), z*cos(b) + x*sin(b)
        return x*cos(c) + y*sin(c), y*cos(c) - x*sin(c), z


# Shared render pivots. On the first wreck variant the near door has swung
# out. The second has lost its engine cover and much of the boot lid.
CARS = (
    Car('west', 'open', -20.497, .649, 9.833, (3.027, 1.495, -2.952)),
    Car('drift', 'broken', -32.271, 2.972, 11.147, (-.234, -.103, .363)),
    Car('bank', 'saloon', -21.787, 1.241, 1.512, (-.306, -.934, 0.)),
    Car('cut', 'broken', -15.249, 1.079, -5.409, (-.069, -.025, .05)),
    Car('cargo', 'saloon', -15.287, .643, 18.528, (.145, -.726, 0.)),
    Car('north', 'broken', -.131, .583, 14.136, (3.1412, .769, 3.1412)),
    Car('roll', 'upturned', 6.108, 1.581, 12.923, (.661, .396, -.48)),
    Car('south', 'saloon', -9.945, .580, -14.656, (0., -.555, 0.)),
    Car('door', 'open', -2.224, .621, -18.001, (0., 1.46, 0.)),
    Car('shell', 'stripped', 12.293, .508, -17.670, (-3.1412, -.333, -3.1412)),
    Car('wheel', 'saloon', 13.418, .579, -6.212, (-3.1412, 1.566, -3.1412)),
    Car('pillar', 'broken', 15.653, .594, 5.008, (0., -.451, 0.)),
    Car('east', 'open', 19.904, .383, -1.014, (0., -1.357, 0.)),
)


def plus(p, q):
    return p[0]+q[0], p[1]+q[1], p[2]+q[2]


def times(v, f):
    return v[0]*f, v[1]*f, v[2]*f


def axis(v, length=1.):
    return times(v, length/hypot(*v))


def cross(u, v):
    x, y, z = u
    a, b, c = v
    return y*c-z*b, z*a-x*c, x*b-y*a


def plane(surface, origin, a, b, u, v):
    normal = axis(cross(a, b))
    right = axis(a)
    up = cross(normal, right)

    def vertex(p):
        x, y, z = plus(p, times(origin, -1))
        du = x*right[0]+y*right[1]+z*right[2]
        dv = x*up[0]+y*up[1]+z*up[2]
        surface.vertex(p, normal, right, up, (u+1.6*du, v+1.6*dv))

    return normal, vertex


def facet(surface, pts, u, v, *, crown=None):
    # Split the vertices along cleavage planes. Sharing a normal across
    # these edges makes even the thinnest blades look rounded.
    a = plus(pts[1], times(pts[0], -1))
    b = plus(pts[-1], times(pts[0], -1))
    normal, vertex = plane(surface, pts[0], a, b, u, v)
    first = len(surface.points)
    for p in pts:
        vertex(p)
    for j in range(2, len(pts)):
        surface.indices.extend((first, first+j-1, first+j))
    if crown is not None:
        # Project the tip on the same face when it turns less than 12°.
        # Keep the shoulder vertices and the exact edge between them.
        p, q = pts[3], pts[2]
        tip_normal = axis(cross(plus(q, times(p, -1)), plus(crown, times(p, -1))))
        if sum(a*b for a, b in zip(normal, tip_normal)) > .979:
            vertex(crown)
            surface.indices.extend((first+3, first+2, first+4))
        else:
            facet(surface, (p, q, crown), u, v)


@dataclass(frozen=True)
class Spar:
    car: Car
    root: tuple
    stem: tuple
    width: tuple
    thickness: tuple
    cut: float
    seed: float

    @property
    def chipped(self):
        return self.cut > .76

    def prism(self):
        a, b = self.width, self.thickness
        offsets = a, b, times(a, -1), times(b, -1)
        base = [plus(self.root, s) for s in offsets]
        tip = plus(plus(self.root, self.stem), times(a, .34*cos(self.seed)))
        shoulder = []
        for i, s in enumerate(offsets):
            bevel = .187 if self.chipped else .09
            h = self.cut*(.89 + bevel*cos(i*pi*.5+self.seed))
            shoulder.append(plus(plus(self.root, times(self.stem, h)), times(s, .77)))
        return base, shoulder, tip

    def blade(self, surface, base, shoulder, tip, u, v):
        # Two broad planes meet along the knife edges. Keep each side
        # independent for a hard break in both the light and the grain.
        # The very thin scales on the gutter start at a slit in the
        # steel. Preserve their entire exposed bevel, including the cap.
        depth = hypot(*self.thickness)
        slit = self.chipped and depth <= .0111
        # Between the full thickness at the root and zero at the tip,
        # a straight line misses a shoulder by at most this much in
        # depth. Keep the ridge wherever that exceeds a centimetre.
        ridge = self.chipped or depth*(1.09*self.cut-.23) > .010
        roots = []
        for i in (0, 2):
            j, k = i+1, (i+2) % 4
            start = len(surface.points)
            along = plus(base[k], times(base[i], -1))
            root = base[i] if slit else base[j]
            rise = plus(shoulder[j] if ridge else tip, times(root, -1))
            _, vertex = plane(surface, base[i], along, rise, u, v)
            for p in (base[i], base[k], shoulder[k], shoulder[i]):
                vertex(p)
            if slit:
                vertex(shoulder[j])
                faces = (0, 1, 4, 1, 2, 4, 4, 3, 0)
            else:
                roots.extend((start, start+4))
                vertex(base[j])
                if ridge:
                    vertex(shoulder[j])
                    faces = (0, 4, 5, 0, 5, 3, 4, 1, 2, 4, 2, 5)
                    if not self.chipped:
                        vertex(tip)
                        faces += (3, 5, 6, 5, 2, 6)
                else:
                    vertex(tip)
                    faces = (0, 4, 3, 3, 4, 5, 4, 1, 2, 4, 2, 5)
            surface.indices.extend(start+n for n in faces)
        if self.chipped:
            facet(surface, shoulder, u, v)
        if roots:
            a, b, c, d = roots
            surface.indices.extend((d, c, b, d, b, a))

    def grow(self, surface, lod):
        # One oblique rhombic prism, terminated by unequal faces. Most
        # are dogtooth points. A short crown gives a broken chisel edge.
        length = hypot(*self.stem)
        if length < (0., .122, .172)[lod]:
            return
        u, v = cos(self.seed), sin(self.seed)
        simple = lod == 2 or (lod == 1 and length < .186)
        base, shoulder, tip = self.prism()
        roots = []
        close = self.car.name == 'west' and lod == 0
        if not lod:
            # Keep the full set of cleavage planes around the two torn
            # panels and on the long western teeth carrying fissures.
            width = hypot(*self.width)
            if not (close and length >= .186 or hypot(*self.thickness) > .65*width):
                # Only collapse a point's shoulders when they fall
                # within a centimetre of its straight root-to-tip edges.
                error = width*(abs(self.cut-.23)+self.cut*(.09+.38*abs(cos(self.seed))))
                if self.chipped or length >= .122 or error > .010:
                    self.blade(surface, base, shoulder, tip, u, v)
                    return
                simple = True
        if simple:
            # At a distance each broad side has a common tangent frame.
            # Keep the crease along the narrow edges of the blade.
            for i in (0, 2):
                start = len(surface.points)
                roots.extend((start+1, start+2))
                facet(surface, (tip, base[i], base[i+1], base[(i+2) % 4]), u, v)
        else:
            for i in range(4):
                j = (i+1) % 4
                roots.append(len(surface.points))
                quad = base[i], base[j], shoulder[j], shoulder[i]
                facet(surface, quad, u, v, crown=None if self.chipped or close else tip)
                if close and not self.chipped:
                    facet(surface, (shoulder[i], shoulder[j], tip), u, v)
            if self.chipped:
                facet(surface, shoulder, u, v)
        # Small ends buried in the steel can close on the existing rim.
        # Keep independent normals for broad bases (over 20 cm²) and
        # for the roots seen through the broken rear window in the west.
        if close or (lod == 0 and hypot(*self.width)*hypot(*self.thickness) > .001):
            facet(surface, base[::-1], u, v)
        else:
            a, b, c, d = roots
            surface.indices.extend((d, c, b, d, b, a))


def spar(car, rng, root, delta, along, half, depth, cut=.53):
    # All dimensions in metres. Only the hanging straws use world down.
    stem = car.direction(*delta)
    b = axis(cross(stem, car.direction(*along)), depth)
    a = axis(cross(b, stem), half)
    return Spar(car, car.point(*root), stem, a, b, cut, rng.random()*tau)


X = (1., 0., 0.)
Z = (0., 0., 1.)


def fringe(car, rng, a, b, long, count):
    # Broken rows hanging from opposite edges of an open window. Long,
    # near-parallel flutes alternate with narrow cleaved shells.
    edge = plus(b, times(a, -1.))
    phase = rng.random()*tau
    for i in range(count):
        t = (i + rng.uniform(.14, .86))/count
        root = plus(a, times(edge, t))
        scale = .56 + .25*sin(8*t + phase) + .19*cos(18*t + phase)
        strength = long*(.24 + scale)*rng.uniform(.44, 1.17)
        for k in range(3):
            reach = strength*(1. if k == 0 else rng.uniform(.23, .79))
            width = (.018 + .096*reach)*rng.uniform(.59, 1.03)
            dx = rng.uniform(-.12, .12)
            dz = rng.uniform(-.17, .17)
            delta = plus(car.down, (dx, .0, dz))
            off = plus(root, times(axis(edge), (k-1)*.025))
            yield spar(car, rng, off, times(delta, reach), edge, width, width*.38,
                       .92 if i%7 == 2 else rng.uniform(.41, .73))


def vein(car, rng, a, b, drift, height, count, *, lip=(.72, -.71, 1.41, .84)):
    # Acicular crystals on the lip of a split panel. The fault bends the
    # whole fan one way. Each new blade steps out of the side of another.
    fault = plus(b, times(a, -1.))
    phase = rng.random()*tau
    for i in range(count):
        t = (i + rng.uniform(.15, .85))/count
        p = plus(a, times(fault, t))
        # Bursts from either side of the fracture have staggered heights.
        # Low scales bridge the dark gap between the larger crystals.
        seam = sin(17*t + phase)
        taper = (.17 + .64*sin(pi*t)**.66 + .22*cos(10*t+phase))*(.87+.28*seam)
        main = axis(plus(drift, times(axis(fault), .48*seam+.31*(t-.5))))
        length = height*taper*rng.uniform(.66, 1.18)
        for j in range(3):
            shear = (j-1)*.34
            right = axis(cross(main, fault))
            tip = plus(main, times(right, shear + seam*.43))
            rise = .043 + length*(1. if j == 1 else rng.uniform(.27, .77))
            width = (.029 + .106*rise)*rng.uniform(.63, 1.11)
            base = plus(p, times(right, shear*.071))
            cut = rng.uniform(.26, .94)
            if j == 0:
                rise_along, rise_across, breadth, cut = lip
                tip = plus(times(main, rise_along), times(right, rise_across))
                width *= breadth
            yield spar(car, rng, base, times(tip, rise), fault, width, width*.48, cut)


@dataclass(frozen=True)
class Straw:
    car: Car
    root: tuple
    stem: tuple
    radius: float
    seed: float

    def grow(self, surface, lod):
        # Rain has wicked over the return lip. A scalloped, fluted collar
        # narrows into a fragile tube with a broken, slightly thicker end.
        length = hypot(*self.stem)
        if length < (0., .089, .146)[lod]:
            return
        profile = ((0., .37), (.122, 1.), (.256, .84), (.405, .49),
                   (.663, .287), (.91, .212), (.987, .255), (1., .034))
        if lod:
            profile = (profile[0], profile[1], profile[3], profile[-1])
        elif length < .115 or self.car.name != 'west':
            profile = (profile[0], profile[1], profile[3], profile[5], profile[-1])
        sides = (7 if self.car.name == 'west' else 4 if length < .122 else 5, 5, 4)[lod]
        rings = []
        for t, size in profile:
            ring = []
            for j in range(sides):
                a = tau*j/sides
                ribs = 1+.17*cos(3*a+self.seed)+.08*sin(4*a-self.seed+5*t)
                radius = self.radius*size*ribs
                x, y, z = plus(self.root, times(self.stem, t))
                y += .013*length*sin(3*a+self.seed)*sin(t*pi)
                drift = .115*self.radius*sin(self.seed+3.1*t)
                ring.append((x+radius*cos(a)+drift, y, z+radius*sin(a)))
            rings.append(ring)
        first = len(surface.points)
        surface.rings(rings, profile, self.seed, self.radius, length)
        if lod or self.car.name == 'west':
            facet(surface, rings[0][::-1], self.seed, .27)
        else:
            # The far end of this collar is inside the wheel arch.
            for j in range(1, sides-1):
                surface.indices.extend((first, first+j+1, first+j))


def arch(car, rng, side, height):
    # Three short leaks above the wheel recess. The stock arch is shared
    # by the open and intact cars, including the 15 mm pressed return.
    for centre, spread, count in ((1.404, .089, 5), (1.59, .193, 11), (1.791, .113, 6)):
        for j in range(count):
            t = (j+rng.random())/count
            x = centre + spread*(t-.5)
            y = .63 - 1.94*(x-1.6)**2
            lip = .952 - .091*(x-1.6)
            reach = height*(.452+.466*sin(pi*t))*rng.uniform(.43, 1.03)
            width = rng.uniform(.017, .031)
            outward = rng.uniform(.006, .021)
            seed = rng.random()*tau
            tip = rng.uniform(-.015, .015)
            p = x, y, side*(lip-.009)
            delta = plus(times(car.down, reach), (tip, 0., side*outward))
            yield Straw(car, car.point(*p), car.direction(*delta), width, seed)


def roof(car, rng, side, start, end, size):
    z, h = {'stripped': (.619, 1.277), 'broken': (.571, 1.306)}.get(car.shell, (.646, 1.325))

    def seal(x):
        return x, h - .122*(x-.12)**2, z*side

    for i in range(3):
        x1 = start + (end-start)*i/3
        x2 = start + (end-start)*(i+1)/3
        yield from fringe(car, rng, seal(x1), seal(x2), size, 6)
        # Thin, stacked fracture lips follow the rain gutter. The ledges
        # share a root but no vertices, leaving air between the tips.
        for j in range(6):
            t = (j+.5)/6
            p = seal(x1+t*(x2-x1))
            for k in range(3):
                root = plus(p, (0., -.018*k, 0.))
                width = rng.uniform(.045, .097)
                pock = .77 + .26*sin(2.84*i + .83*j)
                tip = rng.uniform(.081, .194)*(1-.19*k)*pock
                sweep = .065*sin(i+j*.51)
                yield spar(car, rng, root, (sweep, .049-.012*k, side*tip), X, width, .011, .88)


def split_seal(car):
    # A fork in the split seam where the rear glass used to meet the
    # body. Follow the measured curvature in short, interrupted runs.
    rng = Random('rear window')
    for start, end, size, count in (
        ((1.942, .866, .723), (1.756, .887, .751), .073, 8),
        ((1.588, .921, .741), (1.381, .92, .784), .079, 9),
        ((1.345, .935, .788), (1.163, 1.037, .739), .062, 7),
        ((1.219, 1.002, .767), (1.138, .976, .806), .036, 4),
        ((1.074, 1.091, .716), (1.002, 1.135, .695), .044, 4),
    ):
        seam = plus(end, times(start, -1))
        for i in range(count):
            t = (i + rng.uniform(.14, .86))/count
            root = plus(start, times(seam, t))
            reach = size*(.47+.58*sin(pi*t))*rng.uniform(.82, 1.23)
            flow = (-.41+sin(7*t)*.46, .67, .43+.2*cos(i))
            width = rng.uniform(.018, .035)
            yield spar(car, rng, root, times(flow, reach), seam, width, width*.4, rng.uniform(.46, .79))
            fork = (.027*cos(i), .026, .054+.013*sin(9*t))
            yield spar(car, rng, root, fork, seam, width*.53, .006)


def west(car, rng):
    # From the west ramp the small roof horn and the seated figure line
    # up through the missing rear glass. Leave the centre of that gap open.
    yield from roof(car, rng, 1, .063, .723, .344)
    yield from roof(car, rng, -1, -.28, .177, .241)
    yield from fringe(car, rng, (.84, 1.299, -.49), (.84, 1.317, -.02), .342, 12)
    yield from fringe(car, rng, (.84, 1.302, .25), (.84, 1.287, .56), .187, 7)
    yield from vein(car, rng, (.19, 1.326, .48), (.721, 1.293, .507), (.18, .61, .64), .33, 12)
    # The boot lip is flush with the sloping rear quarter. Slender
    # slivers here keep the old paint visible between the larger teeth.
    yield from vein(car, rng, (1.39, .891, .688), (2.197, .815, .698), (.43, .92, .35),
                    .429, 19, lip=(.66, -.451, .671, .36))
    yield from vein(car, rng, (1.71, .878, -.44), (2.34, .807, -.21), (.49, .53, -.07),
                    .19, 10, lip=(.63, -.411, .72, .54))
    # A previous generation has broken across the aft corner of the lid.
    # This bright fan crosses the long seam from below at its exposed end.
    yield from vein(car, rng, (2.21, .813, .279), (2.32, .803, .607), (.73, .65, .1), .341, 13)
    yield from split_seal(car)
    yield from arch(car, rng, 1, .251)
    yield from vein(car, rng, (-1.88, .863, -.51), (-1.48, .847, -.66), (.09, .64, -.39), .304, 12)


# Tears run along the weakened folds of the steel. Each line is a
# start and end on the panel in scaled local XZ, half-width of missing
# paint, and maximum height of the raised lips. patina.py samples the
# actual height and the paint coordinates of both banks at every LOD.
TEARS = {
    'west': ((1.465+.674j, 2.396+.714j, .034, .065),
             (1.702+.578j, 2.185+.305j, .038, .054),
             (2.209+.141j, 2.343+.619j, .026, .035),
             (1.619-.518j, 2.395-.189j, .022, .041),
             (.135+.532j, .673+.451j, .025, .04),
             (-.371-.455j, .049-.554j, .021, .034)),
    'drift': ((1.725+.704j, 2.311+.694j, .019, .042),),
    'bank': ((-2.37+.63j, -1.445+.681j, .033, .063),),
    'cut': ((-2.148+.819j, -1.502+.805j, .015, .048),),
    'cargo': ((1.559+.529j, 2.042+.59j, .038, .053),
              (-2.425-.583j, -1.502-.744j, .024, .058)),
    'north': ((-1.397-.541j, -1.383+.367j, .023, .029),),
    'roll': ((-.856+.338j, .503+.233j, .039, .074),
             (-.451-.58j, .127-.47j, .036, .055)),
    'south': ((1.592-.536j, 2.156+.495j, .042, .079),
              (1.572-.571j, 2.426-.412j, .028, .047),
              (1.974-.102j, 2.402-.285j, .018, .046),
              (1.778+.641j, 2.423+.546j, .019, .037)),
    'door': ((-1.4+.648j, -2.153+.487j, .024, .041),),
    'shell': ((-.193-.603j, .146-.602j, .014, .046),),
    'wheel': ((-1.422+.196j, -2.384-.363j, .047, .092),
              (-1.771+.058j, -2.379+.432j, .033, .066),
              (-2.505+.509j, -2.167+.69j, .028, .053),
              (-1.372+.254j, -1.39+.72j, .019, .038)),
    'pillar': ((1.864-.683j, 2.308-.642j, .022, .037),),
    'east': ((1.755+.661j, 2.387+.501j, .042, .062),
             (-.101-.584j, .57-.572j, .02, .04)),
}


def fracture(car, rng):
    # The long bearing under a pearl is the metal itself. Leave room
    # between these staggered teeth for the exposed edges of the slit.
    if car.name == 'south':
        sprays = (
            ((1.639, .891, -.49), (1.777, .89, -.197), (.108, .104, .122), 7),
            ((1.984, .871, .128), (2.121, .842, .415), (.112, .085, .092), 6),
            ((2.054, .862, -.133), (2.33, .815, -.248), (.071, .068, -.043), 4),
        )
    else:
        sprays = (
            ((-1.392, .835, .249), (-1.558, .809, .161), (-.143, .124, -.063), 6),
            ((-1.99, .777, .173), (-2.305, .735, .354), (-.139, .154, .065), 7),
            ((-1.92, .781, -.116), (-2.284, .733, -.261), (-.071, .11, -.107), 6),
        )
    for start, end, tilt, count in sprays:
        fault = plus(end, times(start, -1))
        across = axis(cross(fault, (0., 1., 0.)))
        for i in range(count):
            t = (i+rng.random())/count
            root = plus(start, times(fault, t))
            # Broken chips stay close to the split. Isolated thick
            # points lean along the fault instead of crossing it in rows.
            strength = (.46+.57*sin(t*pi))*rng.uniform(.65, 1.08)
            for scale, side in ((1., .053), (.61, -.068)):
                slant = side*(.6*cos(i*2.7)+.4*sin(t*8))
                delta = plus(tilt, times(across, slant))
                pulse = .76+.28*cos(i*3.47+2*t)
                width = rng.uniform(.019, .042)*scale
                stem = times(delta, strength*scale*pulse)
                yield spar(car, rng, root, stem, across, width,
                           width*.72, .92 if i%5 == 2 else rng.uniform(.31, .68))


def deposits(car, rng):
    # Each entry follows a measured line in the original wreck. Rotate
    # cleavage with the steel, let gravity set the direction of the straws.
    def fault(a, b, drift, length, count=12):
        return vein(car, rng, a, b, drift, length, count)

    if car.name == 'west':
        yield from west(car, rng)
    elif car.name == 'roll':
        # The old overturned car was already on its roof when the water
        # arrived. Serried blades emerge from the engine and lower sill.
        yield from fault((-1.37, 1.43, .35), (-1.32, 1.37, .608), (.06, .77, .32), .429, 18)
        yield from fault((-.82, .77, .29), (.34, .77, .215), (-.27, .8, .39), .282, 17)
        yield from fringe(car, rng, (-.84, .866, -.817), (.83, .866, -.817), .38, 29)
        yield from fault((1.83, .735, -.33), (2.18, .786, -.23), (-.7, .64, -.25), .26)
    else:
        side, x0, x1, size = EAVES[car.name]
        yield from roof(car, rng, side, x0, x1, size)
        if car.name in ('cargo', 'bank', 'cut', 'drift', 'south', 'wheel'):
            top = 1.253 if car.shell == 'broken' else 1.298
            yield from fringe(car, rng, (.832, top, -.487 if car.shell == 'broken' else -.56), (.832, top, .147), size*.86, 12)
        if car.name == 'cargo':
            # Leave the ledger visible through the rear quarter.
            yield from fault((1.48, .913, .537), (1.916, .872, .566), (.12, .62, .48), .316, 16)
            yield from fault((-2.42, .703, -.633), (-1.567, .806, -.731), (-.29, .94, -.44), .284)
        elif car.name == 'north':
            # Open boot facing the hill. Trace the flange on the other end.
            yield from fault((-1.93, .682, .78), (-1.438, .756, .791), (-.43, .55, -.34), .421, 17)
            yield from fault((-1.312, .769, -.61), (-1.316, .767, .37), (-.56, .74, .1), .273)
            yield from fringe(car, rng, (-.51, 1.251, -.55), (-.51, 1.268, -.13), .245, 9)
        elif car.name == 'shell':
            # The steel roof is gone except for the narrow rails.
            yield from roof(car, rng, -side, .227, .793, .312)
            yield from fault((1.808, .57, .566), (2.263, .593, .574), (.32, .23, .69), .235)
        elif car.name == 'door':
            yield from arch(car, rng, -1, .215)
            yield from fault((-1.452, .847, .645), (-1.935, .862, .532), (.11, .78, .42), .273, 13)
            yield from fringe(car, rng, (.837, 1.298, -.17), (.837, 1.269, .571), .307, 10)
        elif car.name == 'east':
            yield from fault((1.8, .873, .64), (2.374, .794, .54), (.71, .64, .04), .292, 16)
            yield from fault((.091, 1.318, -.532), (.564, 1.287, -.592), (-.4, .41, -.6), .229)
            yield from fringe(car, rng, (-.514, 1.283, -.528), (-.514, 1.286, -.015), .321, 10)
        elif car.name == 'bank':
            yield from arch(car, rng, 1, .247)
            yield from fault((-2.32, .713, .62), (-1.51, .833, .65), (-.24, .81, .41), .336, 19)
        elif car.name == 'south':
            yield from fracture(car, rng)
            yield from fault((1.53, .909, -.552), (2.431, .791, -.404), (.29, .83, -.53), .294, 16)
            yield from fault((1.878, .85, .61), (2.355, .802, .53), (.48, .73, .02), .163, 9)
            yield from arch(car, rng, -1, .214)
        elif car.name == 'wheel':
            yield from fracture(car, rng)
            yield from fault((-1.312, .814, .287), (-1.324, .821, .695), (.17, .79, .34), .331, 14)
            yield from fault((-2.591, .669, .567), (-2.218, .742, .613), (-.62, .73, .17), .243, 9)
            yield from arch(car, rng, -1, .294)
        elif car.name in ('drift', 'cut', 'pillar'):
            yield from fault((-2.09, .7, .802), (-1.576, .74, .806), (.26, .64, -.42), size*1.14, 16)
            yield from fault((1.823, .784, -.714), (2.216, .681, -.664), (.25, .6, -.61), size*.84, 12)
            if car.name != 'drift':
                yield from fringe(car, rng, (-.518, 1.267, -.19), (-.518, 1.249, .56), size*.8, 11)


# Side, gutter limits, longest pendant. The gaps leave the silhouettes
# of the contents visible from the pedestrian side of the parked cars.
EAVES = {
    'cargo': (-1, -.507, .136, .185),
    'north': (-1, .08, .729, .316),
    'drift': (1, -.35, .72, .411),
    'cut': (1, -.45, .16, .246),
    'door': (1, .12, .721, .248),
    'shell': (1, -.48, .13, .234),
    'south': (-1, -.488, .33, .323),
    'wheel': (-1, -.293, .762, .362),
    'bank': (1, -.44, .315, .45),
    'pillar': (-1, -.429, .543, .368),
    'east': (1, .07, .718, .309),
}


# Deep pockets below the principal strikes. The fracture lines run along
# panel edges, while these larger crystals cut across the grain of the car.
POCKETS = {
    'west': (((1.79, .881, .547), (.04, .81, .58), .46),
             ((2.029, .871, .371), (.47, .83, -.46), .185),
             ((.495, 1.291, .575), (.51, .84, .19), .349),
             ((-.09, 1.327, -.505), (.79, .47, -.35), .258)),
    'bank': (((-1.719, .801, .719), (-.72, .84, .1), .367),),
    'north': (((-1.565, .715, .807), (.47, .75, .28), .316),),
    'cargo': (((1.535, .89, .595), (-.55, .81, .4), .253),),
    'wheel': (((-2.27, .719, .713), (-.28, .851, .64), .387),),
    'south': (((1.672, .886, -.596), (-.58, .77, -.41), .316),),
    'roll': (((-.23, .79, -.497), (.52, .31, -.77), .456),),
    'east': (((2.16, .83, .576), (.63, .49, .31), .321),),
}


def druse(car, rng, root, direction, length):
    # A through-going spear and two shorter broken twins spring from a
    # compact nest of fine angular splinters along the same axis.
    up = axis(direction)
    a = axis(cross(up, X))
    b = axis(cross(up, a))
    for i in range(24):
        phase = i*2.39
        radial = plus(times(a, cos(phase)), times(b, sin(phase)))
        angle = rng.uniform(.14, .59) if i < 3 else rng.uniform(.37, 1.21)
        p = plus(root, times(radial, rng.uniform(.0, .051)))
        height = (1., .78, .65)[i] if i < 3 else rng.uniform(.196, .56)
        tilt = axis(plus(up, times(radial, angle)), height*length)
        width = .019 + height*length*rng.uniform(.09, .173)
        cut = .91 if i%4 == 1 else .54
        yield spar(car, rng, p, tilt, radial, width, width*.56, cut)


def groups():
    for car in CARS:
        rng = Random('spar/'+car.name)
        shapes = list(deposits(car, rng))
        for root, direction, height in POCKETS.get(car.name, ()):
            shapes.extend(druse(car, rng, root, direction, height))
        yield 'wreck_' + car.name, car.x, car.z, shapes


def grow(surface, shape, lod):
    shape.grow(surface, lod)


def check_position(group, x, y, z):
    car = group.shapes[0].car
    assert (car.x, car.z) == (group.x, group.z)
    assert hypot(x, y-car.y, z) < 3.14 and -.85 < y < 5.35, (group.name, x, y, z)


def visuals():
    # The depot staff used the cabins for dry storage. Set these on the
    # original sills, seats and exposed steel, underneath the dripstone.
    cars = {car.name: car for car in CARS}

    def item(name, model, x, y, z, size=1., rotation=None, *, stretch=1.):
        host = cars[name]
        dx, height, dz = host.point(x, y, z)
        alias = COUNTER.get(model, "props/" + model)
        return dict(lib_name=alias, visual_name=alias,
                    position=(host.x+dx, height, host.z+dz),
                    rotation=host.angles if rotation is None else rotation,
                    scale=(size, size*stretch, size))

    # Distribution announcements from the west car. The radio stands in
    # the missing passenger seat and the mouth of the horn faces the ramp.
    yield item('west', 'electric/rupor', -.221, 1.337, .21, 1.13, (0., -1.612, 0.))
    yield item('west', 'electric/radio_b', -.39, .219, -.417, .94)

    # Dry goods on the rear bench with a ledger on the box. One of the
    # water carriers kept a can beside the parcels on the back seat.
    yield item('cargo', 'box/carton_box_01', .657, .49, -.275, .717, stretch=1.44)
    yield item('cargo', 'furniture/book_09', .649, .891, -.281, .843)
    yield item('bank', 'kitchen/can', .689, .484, .445, 1.26)
    yield item('cut', 'box/carton_box_02', .667, .431, .286, .717)

    # The missing boot lid on the north car made a sheltered counter.
    # Sand buries the lower half of the steel chest but leaves both pots clear.
    yield item('north', 'box/steel_box', 2.205, .318, 0., .874, (0., .802, 0.), stretch=1.43)
    yield item('north', 'kitchen/teapot', 2.20, .796, .211, 1., (0., 1.04, 0.))
    yield item('north', 'kitchen/pan_cooker_01', 2.194, .797, -.172)

    # Boxes of dry goods and drinking water kept out of the grit.
    yield item('south', 'box/carton_box_09', .68, .487, .427)
    yield item('door', 'box/carton_box_05', -.482, .217, -.309, .87)
    yield item('door', 'kitchen/woter_tank', .671, .497, -.395, 1.14)

    # The stripped shell has no seats. The bare metal floor carries two
    # upright collectors and a crate sheltered behind the front pillar.
    yield item('shell', 'kitchen/woter_tank', -.462, .147, -.466, 1.33)
    yield item('shell', 'kitchen/woter_tank', -.103, .152, -.458, 1.33)
    yield item('shell', 'box/woodbox_small', .217, .146, .373)
    yield item('pillar', 'kitchen/can', .691, .429, -.352, 1.23)
    yield item('east', 'box/carton_box_03', -.502, .218, -.435, .91)


def check_project(render_visuals, port):
    # A moved host or a different body variant would separate its mineral
    # skin from the sheet metal, even if the new visual still loads.
    from patina import PRIVATE
    for car in CARS:
        model = PRIVATE.format(port) + '_' + car.name
        host, = [v for v in render_visuals if v['lib_name'] == model
                 and dist(v['position'], (car.x, car.y, car.z)) < .001]
        assert host['visual_name'] == host['lib_name'], car.name
        assert dist(host['rotation'], car.angles) < .001, car.name
        assert dist(host['scale'], (1.12,)*3) < .001, car.name
    check_props(render_visuals, visuals())


# Thin, light-transmitting crystals under the existing roof. A vertical
# slit inside a car lights the inventory or kitchen without a search crescent.
# The vector points from the hidden seam to the surface taking the reflection.
WINDOWS = {
    'west': ((-20.04, 1.95, 9.74), (.18, -.03, -.12), 1.39, 1.88),
    'cargo': ((-15.28, 1.90, 17.79), (.13, -.09, -.12), 1.59, 1.51),
    'north': ((-1.01, 1.81, 14.19), (-.18, -.04, .30), 1.55, 2.71),
    'shell': ((12.19, 1.73, -16.96), (.11, -.07, .14), 1.49, 1.9),
}


@dataclass(frozen=True)
class Fissure:
    tooth: Spar
    edge: int
    heights: tuple

    def grow(self, surface, lod):
        # A narrow split across the corner of two faces. Keep the centre
        # just proud of the stone, bury the ends back inside the blade.
        if lod == 2:
            return
        base, shoulder, tip = self.tooth.prism()
        if not self.tooth.chipped:
            base, shoulder = shoulder, (tip,)*4
        sides = []
        for i, height in enumerate(self.heights):
            k = (self.edge+i-1) % 4
            along = plus(shoulder[k], times(base[k], -1))
            line = plus(base[k], times(along, height))
            outward = self.tooth.width if k%2 == 0 else self.tooth.thickness
            relief = (.0031 if i == 1 else -.0011)*(1 if k < 2 else -1)
            centre = plus(line, axis(outward, relief))
            offset = axis(along, .0063 if i == 1 else .0007)
            sides.append((plus(centre, times(offset, -1)), plus(centre, offset)))
        for a, b in zip(sides, sides[1:]):
            facet(surface, (a[0], b[0], b[1], a[1]), .43, .22)


def window_lobes(name, x, z):
    key = name.removeprefix('wreck_')
    if key not in WINDOWS:
        return
    car = next(c for c in CARS if c.name == key)
    # A few long, light-transmitting crystals in the shadow of each leak.
    # Their roots are inside the old steel, even on the stripped frame.
    root = {
        'west': (-.108, 1.334, -.351),
        'north': (.669, 1.229, .571),
        'cargo': (.495, 1.328, -.36),
        'shell': (-.134, 1.251, -.629),
    }[key]
    rng = Random('glint/'+key)
    for dx, reach, width in ((0., .264, .031), (.034, .183, .022), (-.03, .115, .018)):
        delta = plus(times(car.down, reach), (dx*.82, 0., -.024))
        yield spar(car, rng, plus(root, (dx, 0., 0.)), delta, X, width, width*.54)
    if key == 'west':
        # Follow the broken ridge on the near corner of the boot. Leave
        # the roof and wheel in shadow, away from the luminous fissures.
        teeth = list(west(car, Random('spar/west')))
        for point, edge, heights in (
            ((1.706, .861, .692), 3, (.39, .63, .49)),
            ((1.873, .846, .694), 3, (.58, .85, .72)),
            ((1.965, .837, .695), 3, (.85, .64, .77)),
            ((2.305, .804, .563), 0, (.64, .82, .73)),
        ):
            target = car.point(*point)
            tooth = min(teeth, key=lambda s: dist(s.root, target))
            assert dist(tooth.root, target) < .002 and hypot(*tooth.stem) >= .186
            yield Fissure(tooth, edge, heights)


def reflections(light):
    from garage import ROOT
    for name, (point, spill, intensity, radius) in WINDOWS.items():
        key = 'window_' + name
        x, y, z = (p+d for p, d in zip(point, spill, strict=True))
        yield dict(light, name=key, full_name=ROOT + key, position=(x, y-.21, z),
                   intensity=intensity, radius=radius, color=0xffd0bfa5-2**32, affect_specular=True)
    yield dict(light, name='boot_split', full_name=ROOT + 'boot_split',
               position=(-21.29, 1.79, 11.805), intensity=1.54, radius=.91,
               color=0xffdfbf77-2**32, affect_specular=True)
