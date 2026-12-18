"""Remnants of rimstone on the flat deck, between the high gours and the drains."""
from dataclasses import dataclass
from math import cos, dist, sin, tau
from random import Random

from lamina import seam


@dataclass(frozen=True)
class Line:
    name: str
    marks: tuple[tuple[complex, float], ...]
    # Interval between survey marks, former width, crest height, curvature.
    lips: tuple[tuple[float, float, float, float, float], ...]

    def point(self, s):
        i = min(len(self.marks)-2, int(s))
        p, h = self.marks[i]
        q, k = self.marks[i+1]
        return p+(q-p)*(s-i), h+(k-h)*(s-i)


# XYZ on asphalt in both ports. These are broken runs of one waterline.
# Where the parking lanes still show through, the calcite is worn away.
LINES = (
    Line('crossing', (
        (10.42-6.24j, .5785), (9.48-6.78j, .5780), (8.52-7.52j, .5781),
        (8.88-8.54j, .5779), (9.35-9.42j, .5777), (9.31-10.74j, .5775)), (
            (.00, 1.15, .41, .042, .247), (.30, .68, .132, .023, -.081),
            (1.04, 1.53, .153, .026, .129), (1.91, 2.92, .48, .048, -.341),
            (2.78, 3.35, .22, .029, -.163), (3.77, 4.52, .33, .036, -.223),
            (4.38, 4.85, .119, .021, .133))),
    # On the south of the wreck. Stop before the opening into the bonnet.
    Line('bonnet', (
        (12.85-9.49j, .5775), (14.12-9.93j, .5776), (15.65-10.04j, .5780),
        (16.83-9.36j, .5782), (18.22-9.53j, .5782)), (
            (.10, .45, .143, .024, .058), (.54, 1.54, .323, .034, .317),
            (1.29, 1.72, .138, .019, -.067), (2.17, 3.35, .443, .045, -.244),
            (3.22, 3.81, .21, .023, .11))),
    Line('cargo', (
        (-15.41+7.80j, .5852), (-14.12+8.65j, .5846),
        (-12.75+9.42j, .5841), (-11.28+9.82j, .5835)), (
            (.02, .87, .328, .047, .223), (.79, 1.23, .169, .03, -.14),
            (1.58, 2.33, .46, .053, -.25), (2.23, 2.49, .141, .021, -.088),
            (2.69, 2.94, .219, .033, .12))),
    Line('south', (
        (-9.39-3.67j, .5815), (-9.69-5.11j, .5814),
        (-9.48-6.76j, .5814), (-9.13-8.06j, .5814)), (
            (.04, .92, .493, .052, -.268), (.17, .61, .183, .022, .095),
            (1.18, 1.49, .13, .021, -.082), (1.75, 2.54, .369, .041, .203),
            (2.45, 3., .314, .037, .127))),
)


@dataclass(frozen=True)
class Rim:
    a: complex
    b: complex
    floor: float
    grade: float
    width: float
    rise: float
    bend: float
    phase: float

    def samples(self, lod):
        # The large spills carry the luminous seam. Sample their whole
        # meander, thinning only the shallower interrupted strands.
        n = (3 if not lod and self.width < .25 else 4)*round(4+9*abs(self.b-self.a))
        return [i/n for i in range(0, n+1, 2**lod)]

    def contour(self, t):
        delta = self.b-self.a
        across = -1j*delta/abs(delta)
        u = 2*t-1
        edge = max(0., 1.-u*u)**.74
        seed = self.phase
        meander = .138*sin(9*t+seed)+.063*sin(23*t+2*seed)
        rib = .036*cos(48*t-seed+2*meander)+.018*sin(91*t+seed)
        trace = edge*(self.bend*(1.+.38*u)+self.width*(meander+rib))
        p = self.a+t*delta+across*trace
        h = self.floor+self.grade*t
        # A channel cuts down through the crest. It widens on its
        # downstream face and leaves a lip on either side of the notch.
        spill = max(0., 1.-abs(u-.48*sin(2*seed))*4.3)**2
        height = self.rise*(.97+.19*sin(14*t+seed)+.072*sin(56*t-seed)-.79*spill)
        height = min(1., edge*3.)*(height+.012)-.012
        depth = self.width*(.13+.87*edge)*(.84+.13*cos(19*t-seed)+rib)
        return p, across, h, height, depth

    def grow(self, mesh, lod):
        # The same cross section rolls over the outside, undercuts,
        # turns into a scalloped crest and returns through the basin.
        # Sink both edges into the host. There is no horizontal decal.
        section = ((-.68, -.018), (-.46, .24), (-.25, .31), (-.156, .54),
                   (-.084, .57), (-.123, .763), (-.048, .925), (0., 1.),
                   (.035, .96), (.079, .468), (.158, .256), (.49, .172), (.79, -.014))
        if lod:
            keep = (0, 2, 4, 6, 7, 9, 12) if lod == 1 else (0, 4, 7, 10, 12)
        else:
            # Keep the undercut, the near-vertical inner lip and both
            # sunken contacts. The worn ends of the apron only rise a
            # few millimetres and can run straight back into the deck.
            keep = ((0, 2, 4, 5, 6, 7, 8, 9, 10, 12) if self.width >= .25
                    else (0, 2, 4, 5, 7, 8, 9, 10, 12))
        section = tuple(section[i] for i in keep)
        strips = []
        u = -.69*abs(self.b-self.a)
        prev = None
        for t in self.samples(lod):
            p, axis, bed, rise, width = self.contour(t)
            crest = p.real, bed+rise, p.imag
            if prev is not None:
                u += dist(prev, crest)/.59
            prev = crest
            v = .17*cos(self.phase)
            row = []
            for side, tier in section:
                ribs = .067*sin(35*t+side*2.9+self.phase)+.023*sin(63*t-5*side)
                q = p+axis*(width*side*(1.+ribs))
                y = bed+(tier if tier < 0 else rise*tier*(1.+ribs*abs(side)))
                pt = q.real, y, q.imag
                if row:
                    v += dist(pt, row[-1][0])/.59
                row.append((pt, (u, v)))
            strips.append(row)
        mesh.sheet(list(zip(*strips, strict=True)))


@dataclass(frozen=True)
class Bead:
    p: complex
    bed: float
    radius: float
    seed: float

    def grow(self, mesh, lod):
        if lod == 2 or (lod and self.radius < .021):
            return
        profile = ((0., .73), (.43, 1.), (.79, .84), (.944, .63), (1., .18))
        if lod:
            profile = profile[::2]
        else:
            # Preserve the widest ring at the waterline and the break
            # just below the wet end. One slope joins the two.
            profile = profile[:2]+profile[3:]
        n = 5 if lod or self.radius < .021 else 6
        rings = []
        for t, scale in profile:
            ring = []
            for j in range(n):
                a = self.seed-tau*j/n
                r = self.radius*scale*(1.+.117*sin(3*a+2*t)+.042*sin(5*a))
                q = self.p+r*complex(cos(a), sin(a))
                ring.append((q.real, self.bed+self.radius*(1.15*t-.36), q.imag))
            rings.append(ring)
        mesh.rings(rings, profile, self.seed, self.radius, self.radius, tip_normal=1,
                   profile_uv=mesh.stone_uv(rings, self.seed, .44))


@dataclass(frozen=True)
class Seep:
    rim: Rim

    def grow(self, mesh, lod):
        trace = []
        for t in self.rim.samples(lod):
            if .26 < t < .58:
                p, axis, bed, rise, width = self.rim.contour(t)
                trace.append((p+axis*width*.017, bed+rise-.002))
        seam(mesh, trace, .0057, self.rim.phase)


def rims(line):
    center = line.marks[len(line.marks)//2][0]
    rng = Random('limestone / '+line.name)
    for start, end, width, rise, bend in line.lips:
        a, h = line.point(start)
        b, y = line.point(end)
        rim = Rim(a-center, b-center, h, y-h, width, rise, bend, rng.uniform(0., tau))
        yield rim
        if width < .24:
            continue
        # The older, stranded levels are partial arcs, joined to the
        # present crest only at a single spur. Leave the scoured side bare.
        for u, v, size in ((.092, .634, .46), (.54, .905, .31)):
            p, axis, bed, _, w = rim.contour(u)
            q, _, tail, _, d = rim.contour(v)
            yield Rim(p+axis*w*.074, q+axis*d*.52, bed, tail-bed, size*width,
                      .67*rise, size*width*1.08, rng.uniform(0., tau))


def groups():
    for line in LINES:
        center = line.marks[len(line.marks)//2][0]
        shapes = list(rims(line))
        rng = Random('coralloid / '+line.name)
        for rim in tuple(shapes):
            if rim.width < .25:
                continue
            for t in (.26, .71):
                p, axis, bed, _, width = rim.contour(t)
                c = p-axis*width*rng.uniform(.36, .55)
                for _ in range(rng.randint(4, 9)):
                    q = c+axis*complex(rng.uniform(-.041, .041), rng.uniform(-.09, .09))
                    shapes.append(Bead(q, bed, rng.uniform(.009, .036), rng.random()*tau))
        yield 'basin_'+line.name, center.real, center.imag, shapes


def grow(surface, shape, lod):
    shape.grow(surface, lod)


def inclusions(name, x, z):
    line = next(line for line in LINES if name == 'basin_'+line.name)
    # A single wet breach per remnant. The rest holds only reflected light.
    yield Seep(max(rims(line), key=lambda r: r.rise))


def check_position(group, x, y, z):
    assert abs(complex(x, z)) < 3.9 and .55 < y < .654, (group.name, x, y, z)
