"""Fins left where water opened the cracks between the two entrance curtains."""
from dataclasses import dataclass
from math import ceil, cos, dist, sin, tau
from random import Random

from garage import world
from lamina import seam


@dataclass(frozen=True)
class Soffit:
    origin: int
    start: complex
    levels: tuple[tuple[int, ...], ...]

    def local(self, p):
        return complex(*world((1 if self.origin > 0 else -1)*p.real-self.origin, p.imag))

    def height(self, p):
        # Survey at half-metre intervals along and across the broken
        # soffit. The readings are offsets in mm above world Y 4.700.
        u, v = 2*(p-self.start).real, 2*(p-self.start).imag
        i = min(len(self.levels[0])-2, max(0, int(u)))
        j = min(len(self.levels)-2, max(0, int(v)))
        a, b = self.levels[j:j+2]
        s = a[i]+(a[i+1]-a[i])*(u-i)
        t = b[i]+(b[i+1]-b[i])*(u-i)
        return 4.700+.001*(s+(t-s)*(v-j))


WEST = Soffit(-31, 29-1j, (
    (26, 29, 41, 45, 95, 178, 226, 249),
    (26, 34, 46, 58, 76, 146, 206, 265),
    (27, 45, 58, 71, 84, 125, 181, 258),
    (26, 52, 79, 92, 105, 144, 179, 233),
    (26, 49, 78, 107, 126, 157, 180, 203),
    (26, 46, 74, 103, 132, 143, 161, 182),
    (26, 42, 71, 100, 128, 141, 147, 153),
    (26, 39, 68, 96, 124, 144, 159, 174),
    (26, 36, 64, 92, 120, 140, 156, 179),
    (26, 32, 60, 88, 111, 128, 144, 161),
    (20, 21, 32, 54, 76, 81, 98, 145),
))
EAST = Soffit(33, 30.5-3.5j, (
    (59, 64, 68, 72, 73, 75, 76, 76, 76),
    (61, 65, 69, 73, 76, 76, 76, 76, 76),
    (62, 66, 70, 74, 76, 87, 102, 105, 107),
    (63, 67, 71, 75, 101, 126, 141, 148, 155),
    (65, 69, 73, 82, 110, 137, 163, 186, 204),
    (66, 70, 74, 91, 118, 145, 172, 192, 206),
    (66, 70, 75, 100, 127, 154, 181, 194, 209),
    (66, 71, 76, 105, 135, 163, 189, 195, 201),
    (66, 71, 80, 110, 140, 170, 197, 215, 229),
))


# Two different histories. The older fault cuts right across the west
# opening. A second set of thin partitions stops against its blind side.
# On the east the run divided around a dry tongue of exposed concrete.
def tracks(west):
    if west:
        a, b, c = 30.46+.33j, 30.89+.83j, 31.18+1.39j
        d, e, f = 31.11+1.91j, 31.51+2.38j, 31.67+2.83j
        g, h, k = 31.48+.58j, 31.69+1.12j, 31.91+1.75j
        l, m, n = 30.72+1.64j, 30.36+1.15j, 30.83+2.18j
        yield .245, (29.31-.38j, 29.84-.18j, a, b, c, d, e, f, 31.95+3.46j)
        yield .172, (31.22-.61j, 31.29-.17j, g, h, k, 32.31+2.48j)
        yield .136, (29.33+1.01j, m, l, d, n, 30.35+2.74j)
        yield .104, (30.39+3.61j, 30.66+3.14j, 31.15+2.79j, e, 31.84+2.21j, k)
        yield .093, (a, 30.91+.24j, g, 31.98+.39j, 32.37+.69j)
        yield .081, (b, 31.22+.78j, h, 31.97+1.08j, 32.36+1.36j)
        yield .076, (c, 31.61+1.55j, k)
        yield .048, (h, 31.61+1.55j, 31.44+1.85j, d)
        yield .061, (m, 30.62+.77j, b, l, n)
        yield .058, (31.15+2.79j, 31.22+3.17j, 31.56+3.46j)
        yield .052, (29.81+1.83j, 30.37+1.91j, l)
        yield .037, (31.84+2.21j, 32.15+2.07j, 32.34+2.21j)
    else:
        a, b, c = 31.65-1.11j, 32.23-1.40j, 32.61-1.76j
        d, e, f = 33.14-1.69j, 33.31-2.23j, 33.19-2.68j
        g, h, k = 33.74-1.81j, 33.91-1.26j, 33.69-.79j
        l, m, n = 32.62-.82j, 32.15-.48j, 31.68-.24j
        yield .232, (30.81-.17j, 31.32-.62j, a, b, c, d, g, 34.27-2.16j)
        yield .178, (34.15-.23j, k, h, g, 33.67-2.17j, e, f, 33.47-3.24j)
        yield .142, (33.79+.14j, 33.24-.28j, l, m, n, 31.12-.41j)
        yield .132, (31.04-2.05j, 31.48-1.79j, b, 32.21-1.91j, 32.52-2.35j, 32.36-3.02j)
        yield .117, (c, 32.88-2.19j, e)
        yield .084, (d, 33.21-1.16j, k)
        yield .071, (h, 34.26-1.13j)
        yield .069, (c, 32.76-1.24j, l, 32.33-.96j, b)
        yield .057, (a, 31.86-.75j, m, 32.11+.18j)
        yield .047, (31.86-.75j, 32.33-.96j, 32.76-1.24j, 33.21-1.16j)
        yield .044, (32.52-2.35j, 32.88-2.19j, f)
        yield .036, (33.67-2.17j, 33.88-2.59j, 34.23-2.73j)


@dataclass(frozen=True)
class Vein:
    roof: Soffit
    knots: tuple[complex, ...]
    depth: float
    phase: float

    def samples(self, lod):
        # Keep the junctions exactly shared, but erode each free edge at
        # its own rate. Coarser meshes take a subset of the same stations.
        distance = 0.
        for i, (a, b) in enumerate(zip(self.knots, self.knots[1:])):
            n = 4*ceil(abs(b-a)*(10 if self.depth > .12 else 7))
            for j in range(0, n, 2**lod):
                f = j/n
                yield i+f, distance+f*abs(b-a)
            distance += abs(b-a)
        yield len(self.knots)-1, distance

    def station(self, t, run):
        i = min(int(t), len(self.knots)-2)
        f = t-i
        a, b = self.knots[i:i+2]
        before = self.knots[max(i-1, 0)]
        after = self.knots[min(i+2, len(self.knots)-1)]
        axis = (b-before)*(1.-f)+(after-a)*f
        # Creases may change direction sharply around broken concrete.
        # Keep the shoulder inside its bend instead of folding it over.
        if abs(axis) < .21*abs(b-a):
            axis = b-a
        across = -1j*(self.roof.local(a+axis)-self.roof.local(a))/abs(axis)
        s = self.phase
        split = sin(12*run+s)+.27*sin(32*run-s)+.13*cos(51*run)
        p = a+f*(b-a)+.032j*(b-a)/abs(b-a)*split*sin(.5*tau*f)
        fringe = max(0., cos(19*run+.62*split+s))**3
        taper = min(1., 3.8*min(t, len(self.knots)-1-t))**.56
        fall = taper*self.depth*(.67+.26*cos(5*run+s)+.14*split+.34*fringe)
        top = self.roof.height(p)+.032
        width = (.016+.37*self.depth)*(.37+.63*taper)*(.86+.19*split+.12*fringe)
        # Exposed septa are often thinner on top than at the split keel.
        shift = (.34*sin(4*run+s)+.12*split)*width
        return self.roof.local(p), across, top, .017+fall, width, shift

    def sculpt(self, surface, lod):
        if self.depth < (0., .057, .12)[lod]:
            return
        profile = ((-1.42, 0.), (-.79, .205), (-.34, .302), (-.25, .48),
                   (-.088, .76), (-.18, .90), (-.113, .97), (.04, 1.),
                   (.15, .93), (.124, .73), (.31, .54), (.42, .34),
                   (.94, .16), (1.29, 0.))
        if lod or self.depth < .11:
            subset = (0, 3, 5, 7, 9, 11, 13) if lod < 2 else (0, 5, 7, 11, 13)
            profile = tuple(profile[k] for k in subset)
        # Thin branches terminate in the concrete. Keep their knots
        # and halve the intermediate sections. Every vein carrying a
        # pocket or a separate straw retains the full placement grid.
        samples = list(self.samples(1 if not lod and self.depth < .11 else lod))
        keep = range(len(profile))
        if not lod:
            if self.depth >= .11:
                # The split lip remains intact. Join the long cheeks
                # across their shallow turns into the buried shoulders.
                keep = (0, 2, 3, 5, 6, 7, 8, 9, 11, 13)
            elif self.depth < .057:
                keep = (0, 2, 3, 4, 6)
        panels = []
        tile = .63 if self.depth > .12 else .52
        for t, run in reversed(samples):
            p, side, top, depth, width, skew = self.station(t, run)
            section = []
            u = (.5*samples[-1][1]-run)/tile+.24*sin(self.phase)
            v = .25*cos(self.phase)
            for x, f in profile:
                q = p+side*(width*x+skew*f)
                y = top-depth*f+.006*sin(41*run+4*x)*f
                xyz = q.real, y, q.imag
                if section:
                    v += dist(section[-1][0], xyz)/tile
                section.append((xyz, (u, v)))
            # Retain the same measured arc lengths as the full cut.
            panels.append([section[i] for i in keep])
        surface.sheet(list(zip(*panels, strict=True)))


@dataclass(frozen=True)
class Pocket:
    vein: Vein
    start: float
    end: float

    def grow(self, mesh, lod):
        trace = []
        for t, d in self.vein.samples(lod):
            if self.start <= t <= self.end:
                p, side, top, depth, width, skew = self.vein.station(t, d)
                trace.append((p+side*(skew+.04*width), top-depth+.006*sin(41*d+.16)))
        seam(mesh, trace, .008, self.vein.phase)


def veins(west):
    rng = Random('spalled limestone, west' if west else 'breccia, east')
    for depth, path in tracks(west):
        yield Vein(WEST if west else EAST, path, depth, rng.uniform(0., tau))


def inclusions(west):
    paths = list(veins(west))
    for i, a, b in ((0, 2.31, 3.18), (0, 4.65, 5.34), (1, 1.72, 2.36), (2, 1.46, 2.23)):
        yield Pocket(paths[i], a, b)


def points(vein):
    """Pairs of new straws under the thicker water-bearing joints."""
    if vein.depth < .13:
        return
    rng = Random(vein.phase)
    samples = list(vein.samples(0))
    for _ in range(round(vein.depth*len(vein.knots)*2.3)):
        centre = rng.randrange(3, len(samples)-3)
        for j in range(rng.choice((2, 3, 5))):
            i = centre if not j else centre+rng.randint(-2, 2)
            p, axis, top, drop, width, slip = vein.station(*samples[i])
            q = p+axis*(.83*slip+width*rng.uniform(-.135, .12))
            extension = rng.uniform(.066, .185) if not j else rng.uniform(.016, .092)
            yield q, top, top-drop-extension, width*rng.uniform(.17, .42), rng.random()*tau
