"""Calcite growing around the six native search volumes, measured in metres."""
from dataclasses import dataclass
from math import cos, dist, sin, tau
from random import Random

from garage import Growth, ROOT


@dataclass(frozen=True)
class Find:
    name: str
    centre: tuple[float, float, float]
    feet: tuple[float, float, float]  # tested approach at which to aim
    floor: float                     # host surface directly below the pearl

    @property
    def facing(self):
        delta = complex(self.feet[0]-self.centre[0], self.feet[2]-self.centre[2])
        return delta/abs(delta)

    def reflection(self, template):
        x, y, z = self.centre
        # A cold glint catches the turned edge of the bonnet, clear of
        # the warm pool cast by a live Sponge over the centre panel.
        # Onyx lies inside a joint. Catch the new lip above its buried case.
        height, offset = (.093, .143) if self.name in SPONGE_SITES else (.230, .160)
        d = self.facing*(.134j if self.name == 'bonnet' else offset)
        if self.name == 'ribs':
            # The sleeper's last intake of water. Light escaping the
            # split on the wrist side catches the bottle and jaw below.
            height, d = .146, -.37-.215j
        name = 'pearl_' + self.name
        # Reflected light marks the mineral even between births. Only a
        # present artifact carries the game's own particle and prompt.
        tint = 0xffd4dda0 if self.name in SPONGE_SITES else 0xffefcb87
        return dict(template, name=name, full_name=ROOT + name,
                    position=(x+d.real, y+height, z+d.imag), color=tint - 2**32,
                    intensity=1.09 if self.name == 'bonnet' else 1.65,
                    radius=.68 if self.name == 'bonnet' else 1.12, affect_specular=True)


@dataclass(frozen=True)
class Niche(Find):
    post: complex


@dataclass(frozen=True)
class Wreck(Find):
    fall: complex  # height gradient of bonnet / boot panel in world XZ


@dataclass(frozen=True)
class Remains(Find):
    pass


# Two nacre pockets sheltered by curtains, two trapped in sheet metal,
# two in the rib cages. Keep this explicit order for the native core.
SITES = (
    Niche('flute', (-14.94, 1.52, 5.58), (-13.906, .583, 5.204), 1.39, -15.653+5.842j),
    Wreck('bonnet', (13.427, 1.662, -7.972), (11.851, .583, -8.250), 1.532, .0+.092j),
    Remains('spine', (-23.329, 1.158, 10.672), (-24.282, .851, 11.222), 1.035),
    Niche('choir', (12.15, 1.52, 1.98), (13.103, .606, 1.43), 1.39, 11.436+2.245j),
    Wreck('boot', (-8.347, 1.695, -15.647), (-6.961, .644, -16.447), 1.562, -.040+.025j),
    Remains('ribs', (-4.620, 1.094, -12.218), (-4.996, .583, -13.252), .970),
)
SPONGE_SITES = frozenset({'flute', 'spine', 'bonnet'})
RADIUS, HALF_HEIGHT = .3, .235


@dataclass(frozen=True)
class Sheet:
    """A folded face cut through the skin of the column."""
    site: Niche
    sections: tuple
    phase: float

    def grow(self, mesh, lod):
        from wrecks import facet
        wet = self.site.name == 'flute'
        axis = axis_of(self.site)
        # Each section cuts right back into the existing abutment. The
        # two long sides belong to the crack and the outside of the wall.
        rings, profile = [], []
        for u, foot, head, toe, brow in self.sections:
            span = head-foot
            a = self.phase+.42*u
            rake = .9*sin(a)+.8*cos(.53*a)
            back = max(toe+23, brow+24, 64-3*cos(.16*u))
            rib = min(3.2, .10*span)
            def point(height, depth):
                # Lose the fracture in the original rock, so a player
                # looking up sees a crease rather than a cut across it.
                setback = recession(height, depth)
                shear = 0. if wet else .062*(height-152)
                p = axis*complex(u+shear, depth+setback)*.01
                return p.real, height*.01, p.imag
            # Water has cut an angled runnel into the top of the
            # fracture. Just the short section below the mineral is
            # level. Rise sharply as soon as the crack turns inward.
            lip = .76+.55*cos(.49*u)
            rear = .49*back
            curl = max(0., min(1., (172-head)/14)) if foot < 90 else 0.
            ring = [point(head, brow+lip),
                    point(head, max(12., brow+8)),
                    point(head+curl*(6+4*rake), max(brow+13, rear-9)),
                    point(head-rib, back-4),
                    point(head-.29*span, back),
                    point(foot+.5*span, back+1.5),
                    point(foot+rib, back),
                    point(foot, toe+3),
                    point(foot+rib, toe)]
            # The exposed side retreats and folds unevenly as the
            # water runs down. Keep the two torn edges sharp.
            for f in ((.17, .27, .42, .53, .68, .84), (.25, .48, .77), (.48,))[lod]:
                ripple = .65*sin(a+4*f)+.46*cos(.6*a-7*f)
                depth = toe+(brow-toe)*f+rib*ripple
                ring.append(point(foot+span*f, depth))
            ring.append(point(head-rib, brow+.53*rake))
            profile.append(((u-self.sections[0][0])/(self.sections[-1][0]-self.sections[0][0]), 1.))
            rings.append(ring[5:]+ring[:5])
        if wet:
            mesh.rings(rings, profile, self.phase, .37, 1.14)
        else:
            for j, (left, right) in enumerate(zip(rings, rings[1:])):
                for i in range(len(left)):
                    facet(mesh, (left[i-1], left[i], right[i], right[i-1]), self.phase+.17*i, .27*j)
            facet(mesh, rings[-1], .23, .38)
        facet(mesh, rings[0][:1]+rings[0][:0:-1], .21, .59)


def recession(height, depth):
    return max(0., 55-depth)*min(.86, max(0., (height-239)/43))


# Horizontal coordinate along the post face, heights of the lower and
# upper breaks, then their setbacks from the find. All in centimetres.
# The wet seam runs diagonally down the whole west face. Over the east
# crack one rock blade goes nearly to the floor, the other is snapped off.
FACES = {
    'flute': (
        ((-45,62,97,32,31), (-37,57,102,23,17), (-29,52,111,12,8), (-23,52,127,7,3),
         (-14,54,132,12,4), (-10,51,138,4,0), (-3.2,54,145.625,5,-5.1),
         (3.4,53,145.625,3,-3.65), (9,54,144,8,1), (15,51,152,14,9),
         (19,56,158,17,18), (23,54,172,24,24), (28,58,188,30,28), (36,57,205,40,36)),
        ((-46,105,279,26,34), (-41,119,289,17,28), (-34,127,298,8,17),
         (-30,133,296,6,9), (-21,145,293,2,6), (-16,161,294,7,10),
         (-8,168,288,5,4), (1,178,291,2,8), (9,191,293,13,15),
         (16,186,289,8,11), (25,210,293,14,13), (32,217,286,22,18), (44,222,282,30,27)),
        ((-44,67,144,31,26), (-31,60,158,24,17), (-19,65,161,17,12),
         (-11,77,174,18,17), (3,90,221,15,20), (12,104,224,20,16),
         (21,115,239,26,23), (35,137,269,41,38))),
    'choir': (
        ((-17,65,136,18,8), (-9,56,149,7,-1), (-3.2,54,152.02,4,-3.9),
         (3.3,57,152.02,7,-5.3), (9,55,142,-1,2), (12,57,131,5,12), (21,56,115,17,20)),
        ((-46,63,269,31,32), (-41,54,296,22,24), (-33,56,291,11,14),
         (-27,53,298,7,9), (-23,51,294,5,4), (-18,54,296,1,1),
         (-16,60,293,11,5), (-11,63,289,14,21), (-5,72,285,23,24)),
        ((-6,64,285,25,26), (3,56,277,19,25), (11,53,259,17,18),
         (17,56,246,14,11), (21,59,233,14,18), (26,53,228,19,19),
         (31,58,208,25,24), (37,55,182,28,30), (41,54,171,37,35)),
        ((-34,196,280,18,21), (-20,205,293,17,14), (-9,189,292,16,7),
         (1,196,292,13,6), (11,220,294,9,3), (18,233,293,8,16),
         (33,252,282,15,21), (43,257,280,23,31))),
}


# Hairline seeps run obliquely along the wet fracture. In the
# deeper cut the exposed veins are almost vertical, like its grain.
# u, depth and elevation in cm, in the same frame as the host.
SEEPS = {
    'flute': (
        ((-27,10,113), (-23,4,126), (-17,3,129), (-12,3,131), (-9,1,135)),
        ((-19,4,128), (-14,2,130), (-11,1,129), (-8,-1,136), (-6,-1,138)),
        ((6,2,140), (9,1,144), (12,7,147), (15,8,152), (18,16,155), (21,23,156)),
        ((-22,5,148), (-20,3,158), (-18,5,165), (-16,8,178))),
    'choir': (
        ((-21,4,139), (-19,1,148), (-18,1,154), (-16,4,164), (-15,10,176)),
        ((-17,7,158), (-16,4,162), (-15,6,173), (-13,13,182)),
        ((.1,-2,121), (2,-4.5,131), (2.8,-3.6,141), (3.4,-5.7,149), (5,-1,146)),
        ((14,14,140), (16,12,153), (18,11,166), (20,15,175))),
}


# Torn laminations running into the fracture from its flanks.
FOLDS = {
    'flute': (
        ((-25,6,117), (-19,3,121), (-14,2.4,129), (-9,-1,132), (-6,-1,131)),
        ((-15,4,126), (-11,0,124), (-7,-2,134), (-5,-4,140), (0,-2,139)),
        ((-8,-1,135), (-4,-4,139), (1,-5,142), (4,-3,144), (7,2,142)),
        ((3,-1,140), (6,-3,138), (8,0,141), (13,7,147)),
        ((10,7,144), (14,7,148), (18,16,151), (23,25,163))),
    'choir': (
        ((-11,4,122), (-9,1,136), (-7,-2,143), (-6.5,-2,148), (-4,.5,149)),
        ((-7,1,131), (-5,-1,142), (-3,-4,148), (-1,-3,151), (1,-2,147)),
        ((-5,-2,138), (-3,-2,139), (-1,-4,129), (0,-1,133)),
        ((2,-1,119), (3,-4,132), (4,-4,143), (4.7,-4,149), (6,2,144))),
}


def fissure(site, rng):
    axis = axis_of(site)
    wet = site.name == 'flute'
    sheets = [Sheet(site, rows, rng.random()*tau) for rows in FACES[site.name]]
    stone = sheets[1:]
    nacre = []
    # The exposed grain is gravity-drawn on the wet side, tightly
    # compressed against one wall of the dry fissure on the other.
    for i, rows in enumerate(FACES[site.name]):
        for left, right in zip(rows, rows[1:]):
            for n in range(3 if wet else 2):
                t = (n+rng.uniform(.14,.86))/(3 if wet else 2)
                u, foot, head, toe, brow = (a+t*(b-a) for a,b in zip(left, right, strict=True))
                rising = i == 0 or i == 2 and not wet
                length = (head-foot)*rng.uniform(.55,.93)
                drift = .015*sin(.4*u+i)
                if not wet:
                    drift += .00062*length*(1 if rising else -1)
                    u += .062*((foot if rising else head)-152)
                depth = toe if rising else brow
                h = foot if rising else head
                shift = recession(h, depth)
                centre = axis*complex(u, depth+shift)*.01
                retreat = (brow-toe) if rising else (toe-brow)
                step = axis*complex(drift, retreat*.007-shift*.01)
                bulge = -.24*shift*.01j*axis
                root = (centre.real, h*.01, centre.imag)
                stone.append(Growth(root, (-length if rising else length)*.01,
                                    rng.uniform(.033,.073), .67, -.36,
                                    rng.random()*tau, bend=(bulge.real, bulge.imag),
                                    reach=(step.real, step.imag)))
    level = 145.625 if wet else 152.02
    for trace in FOLDS[site.name]:
        points = tuple((u, v, y-level, rng.uniform(.95,2.1), rng.uniform(2.2,5.6))
                       for u, v, y in trace)
        stone.append(Stratum(site, axis, points, rng.uniform(-.17,.23)))
    for trace in SEEPS[site.name]:
        points = tuple((u, v, y-level, rng.uniform(.41,.78), 1.56)
                       for u, v, y in trace)
        nacre.append(Stratum(site, axis, points, rng.uniform(-.17,.23)))
    stone.extend(mantle(site))
    stone.append(sheets[0])
    return stone, tuple(nacre)


def axis_of(site):
    # In plan, the near side of a fault is its negative transverse axis.
    if isinstance(site, Niche):
        direction = complex(site.centre[0], site.centre[2])-site.post
        return 1j*direction/abs(direction)
    # From the windscreen down the bonnet, across the torn boot, along a
    # pair of ribs on the west body and down the other spine respectively.
    axis = {'bonnet': .50-.87j, 'boot': .87+.50j,
            'spine': -.340-.939j, 'ribs': .953-.304j}[site.name]
    return axis/abs(axis)


@dataclass(frozen=True)
class Stratum:
    """A sloping, broken bed of stone intersecting the structure beneath."""
    site: Find
    axis: complex
    stations: tuple
    phase: float

    def grow(self, mesh, lod):
        from wrecks import facet
        wet = self.site.name in SPONGE_SITES
        # A horizontal patch about 7 cm across disappears under the find.
        # The first three points of the sponge rest 63.8–64.5 mm below
        # its pivot. The underside of the Onyx case is 0.12 mm above it.
        bed = self.site.centre[1]+(-.06375 if wet else .00020)
        profile = []
        rings = []
        keep = ((0,1,2,3,4,5,6,7,8), (0,1,2,4,5,6,7), (0,1,4,6,7))[lod]
        for run, offset, level, width, drop in self.stations:
            t = (run-self.stations[0][0])/(self.stations[-1][0]-self.stations[0][0])
            profile.append((t, width*.01))
            # The section breaks more steeply on the exposed side. Keep
            # the split line crooked even where it crosses bare steel.
            slip = sin(5.9*t+self.phase)
            cut = cos(13*t-1.6*self.phase)
            rim = ((-.55+.059*slip, 0), (.60+.074*cut, 0),
                   (.91+.10*slip, .073), (1.11+.06*cut, .41),
                   (.63+.14*cut, .95), (-.18, 1.),
                   (-.82+.08*slip, .78), (-1.145+.063*cut, .30-.025*slip),
                   (-.957+.074*slip, .079))
            ring = []
            for n in keep:
                side, down = rim[n]
                edge = cos(self.phase+.39*n+18*t)
                # One shear along the whole bed keeps short bends from folding.
                across = offset+width*(side+.06*edge*down)
                p = self.axis*complex(run+.11*across*sin(self.phase), across)*.01
                height = bed+.01*(level-drop*down*(1+.11*edge))
                ring.append((p.real, height, p.imag))
            rings.append(ring)
        if wet:
            mesh.rings(rings, profile, self.phase, .14,
                       (self.stations[-1][0]-self.stations[0][0])*.01)
        else:
            # One normal per cleaved face, no shine across the fracture.
            for k, (a, b) in enumerate(zip(rings, rings[1:])):
                for i in range(len(a)):
                    facet(mesh, (a[i-1], a[i], b[i], b[i-1]), .18*i, .27*k+self.phase)
            facet(mesh, rings[-1], .23, .42)
        facet(mesh, rings[0][::-1], .31, .76)


# Stations in centimetres along the split: distance, lateral displacement,
# height relative to the contact, half-width and depth into the host.
# Sponge follows a worn watercourse. Onyx catches on a much sharper ledge.
COURSES = {
    'bonnet': (
        ((-36, 1,-14,1,6), (-30,2,-8,4,13), (-18, 0,-4,4,16), (-11,-1,-2,5,20),
         (-5, 0,0,7,21), (5,0,0,7,22), (11,1,-3,5,20), (18,3,-9,4,14),
         (24,2,-7,5,17), (36,0,-18,1,7)),
        ((-31,3,-11,2,11), (-23,6,-7,4,17), (-14,9,1,4,24),
         (-5,8,-2,3,20), (9,5,-4,4,19), (18,4,-12,3,13), (28,2,-17,2,7)),
        ((-16,-4,-7,3,14), (-7,-5,-5,4,17), (5,-6,-9,3,14),
         (16,-3,-10,4,14), (21,-4,-14,3,12), (32,-1,-17,2,9))),
    'boot': (
        ((-36,1,-16,1,5), (-26,2,-11,3,10), (-18,0,-12,5,10), (-10,-1,-4,4,16),
         (-5,0,0,7,22), (5,.4,0,7,22), (14,1,-3,6,21),
         (19,-2,-9,4,14), (25,0,-12,4,12), (32,-2,-19,1,6)),
        ((-27,3,-14,2,8), (-19,6,-6,5,18), (-14,8,2,3,24), (-8,6,-3,4,20),
         (3,5,-5,4,20), (12,4,-11,2,12)),
        ((-16,-2,-11,3,10), (-8,-6,-9,4,16), (4,-5,-6,3,19),
         (14,-5,-5,5,19), (21,-4,-13,4,11), (28,-2,-16,2,9))),
    'spine': (
        ((-17,2,-17,1,4), (-13,2,-11,2,6), (-9,1,-6,3,7),
         (-4.5,.1,0,6,10), (4.8,0,0,6,10), (8,1,-4,3,8), (13,3,-11,2,6), (14,5,-19,1,3)),
        ((-14,6,-15,1,4), (-10,7,-9,2,6), (-5,7,-5,2,7),
         (2,6,-3,3,9), (8,8,-6,2,7), (13,10,-12,1,5))),
    'ribs': (
        ((-16,3,-14,1,4), (-11,0,-9,3,8), (-8,1,-5,3,12), (-4.6,0,0,6,16),
         (4.5,0,0,6,15), (8,-1,-3,4,12), (11,1,-8,3,8), (19,3,-15,1,5)),
        ((-12,-6,-13,2,5), (-5,-5,-7,3,8), (2,-5,-5,3,10),
         (9,-6,-8,3,11), (14,-3,-15,1,4))),
}


def veins(site, axis, rng):
    # Repeated bedding, long on the walls and much shorter on bone.
    # Each overlapping flake tapers back into the seam at a different
    # angle, exposing a fresh break on only one side.
    wet = site.name in SPONGE_SITES
    for i, trace in enumerate(COURSES[site.name]):
        for j, (a, b) in enumerate(zip(trace, trace[1:])):
            front = 1 if i == 1 and j%2 else -1
            if (i+j)%3 == 2:
                front *= -1
            length = b[0]-a[0]
            start = rng.uniform(.02, .14)
            tip = rng.uniform(.87, 1.36)
            chip = rng.uniform(.8, 1.36)
            points = []
            for t, reach, down, breadth in ((start,.26,.38,.15), (.35,.98,.12,.43),
                                             (.72,chip,.20,.36), (tip,.89,.41,.05)):
                run = a[0]+t*length
                off, h, width, drop = (x+(y-x)*min(1.,max(0.,t))
                                       for x,y in zip(a[1:], b[1:], strict=True))
                edge = off+front*reach*width
                thick = width*breadth*(1.17 if wet else .72)
                points.append((run, edge, h-down*drop, thick, (.46-.29*t)*drop))
            yield Stratum(site, axis, tuple(points), rng.random()*tau)


def film(site, axis, rng):
    # A thin wet line tracks only part of the break. Tuck both ends
    # and one or two points on its length back into the stone.
    for i, trace in enumerate(COURSES[site.name][1:]):
        samples = []
        for j, (run, off, h, width, drop) in enumerate(trace):
            offset = off-width*(.42+.47*cos(1.9*j+i))
            level = h+.24-.13*sin(j*.91)
            if j == 0 or j == len(trace)-1 or j%3 == 2-i:
                level -= 2.
            samples.append((run, offset, level, rng.uniform(.31,.63), 2.5))
        yield Stratum(site, axis, tuple(samples), rng.random()*tau)


@dataclass(frozen=True)
class Fault:
    """One side of a crystal-bearing joint, cut lengthwise through the host."""
    site: Find
    course: tuple
    side: int
    seed: float

    def grow(self, mesh, lod):
        from wrecks import facet
        axis = axis_of(self.site)
        rings = []
        for u, inner, outer, height, root in self.course:
            phase = self.seed+.49*u
            width = outer-inner
            span = height-root
            def point(v, y):
                p = axis*complex(u, v*self.side)*.01
                return p.real, self.site.centre[1]+y*.01, p.imag
            # Clip the flanks more deeply below the dark crystal. At
            # full growth its blue tip stands 71.5 mm above the inclusion.
            a = sin(phase)
            b = cos(.61*phase)
            ring = [point(inner, height-min(.23*span,5.1+1.6*b)),
                    point(inner+width*(.25+.04*a), height-.58+.45*a),
                    point(inner+width*(.61+.09*b), height+.13*a),
                    point(inner+width*(.9+.023*a), height-.32+.2*b),
                    point(outer, height-.22*span),
                    point(outer-.19*width, root+span*(.27+.11*a)),
                    point(inner+width*(.43+.19*b),root),
                    point(inner+.10*width, root+.12*span),
                    point(inner, root+.53*span)]
            if lod == 1:
                del ring[8], ring[2]
            if lod == 2:
                ring = [ring[n] for n in (0,1,3,4,6,7)]
            rings.append(ring if self.side > 0 else ring[::-1])
        for j, (a, b) in enumerate(zip(rings, rings[1:])):
            for i in range(len(a)):
                facet(mesh, (a[i-1], a[i], b[i], b[i-1]), self.seed+.13*i, .17*j)
        for rim in (rings[0][::-1], rings[-1]):
            hub = tuple(sum(axis)/len(rim) for axis in zip(*rim))
            for i, p in enumerate(rim):
                facet(mesh, (hub, rim[i-1], p), self.seed, .12)


# Section stations along each joint in cm. Run, both offsets, height
# and the depth of the fracture where it meets the host beneath.
JOINTS = {
    'choir': (
        ((-25,-4,4,-3,-47), (-18,-5,9,14,-32), (-13,-3,14,17.4,-25),
         (-9,-1,17,16.9,-32), (-6,5.7,16,16.5,-28), (-1,5.9,17,16.5,-28),
         (4,5,16,16.7,-15), (8,1,13,14,-16), (11,-4,10,14,-12),
         (16,-9,4,3,-23), (21,-12,-6,-6,-30)),
        ((-24,-2,17,13,-20), (-16,-3,14,16.8,-11), (-10,-1,18,18,-7),
         (-6,6,20,24,-7), (0,7,24,19,-5), (5,6,22,18,-5),
         (10,-2,18,16.35,-6), (14,-5,14,16.3,-8), (21,8,18,6,-16))),
    'boot': (
        ((-32,-3,3,-10,-20), (-25,-4,9,8,-20), (-17,-6,11,16,-19),
         (-14,-2,15,22,-15), (-9,-1,18,18.5,-17), (-6,5,17,16.6,-16),
         (-3,6,18,16.5,-13), (2,5.7,17,16.2,-17), (6.5,4,16,16.33,-12),
         (9,0,15,16.4,-12), (13,-5,13,16.3,-14), (18,-6,9,9,-16),
         (21,-6,6,-5,-16), (28,-2,7,-13,-20)),
        ((-29,-3,5,-4,-17), (-19,-2,11,11,-16), (-14,-3,11,19,-16),
         (-9,-1,15,25,-15), (-5,7,17,18,-13), (0,6,16,18.4,-13),
         (6,4.8,16,16.8,-11), (9,0,13,17,-12), (14,-1,7,8,-16),
         (24,0,8,-6,-13))),
    'ribs': (
        ((-17,-4,5,4,-11), (-14,-4,11,20,-10), (-9,-2,15,17,-9),
         (-6,5,16,16.9,-6), (-1,5.5,16,16.1,-7), (5,4.5,17,16.8,-7),
         (9,-2,14,16.8,-9), (14,-3,9,21,-8), (18,-2,8,1,-10)),
        ((-18,-4,5,9,-8), (-12,-3,11,22,-10), (-8,0,14,19,-11),
         (-4,6,17,17.9,-10), (-1,6.1,16,16.3,-11), (1,5.8,15,11,-11), (6.2,4,14,12,-11),
         (10,0,14,16.6,-11), (14,-3,9,17,-11), (22,-2,4,3,-11))),
}


# Broken bedding running past the crystal into the split steel,
# through the ribs and down the column respectively.
LEAVES = {
    'boot': (
        ((-25,-3,6,3,21), (-15,-12,16,6,24), (-8,-17,13,5,21),
         (2,-15,6,6,21), (9,-17,1,3,17), (18,-6,-5,2,13)),
        ((-20,-6,9,2,14), (-13,-14,19,4,19), (-6,-15,16,4,8), (1,-17,11,2,7)),
        ((-26,-1,-5,2,12), (-14,-10,5,5,11), (-5,-18,-2,5,15), (6,-13,-6,3,8)),
        ((-11,-15,8,2,14), (-5,-18,11,3,16), (4,-18,10,5,17),
         (11,-13,15,4,10), (16,-8,12,3,12), (21,-4,-1,2,9)),
        ((2,-14,1,1,10), (8,-16,3,3,16), (14,-13,8,6,19), (23,-6,-3,2,11), (30,-4,-9,2,7)),
        ((13,-1,12,3,16), (19,-2,7,5,14), (26,-1,-7,4,9), (33,-1,-10,1,6)),
        ((-13,-12,12,3,14), (-9,-14,18,3,10), (-5,-14,16,3,8), (1,-13,15,3,9), (7,-17,6,2,5)),
        ((-22,-7,7,2,12), (-15,-12,16,2,10), (-11,-12,17.1,2.4,6),
         (-6,-15,14,2,5), (-1,-16,11,1,6)),
        ((1,-15,10,2,9), (3,-15,15,3,7), (7,-14,16.3,1,8),
         (9,-17,13,2,7), (16,-9,11,1,4)),
        ((-19,4,15,3,19), (-13,6,21,6,18), (-9,10,22,6,18), (-3,12,18,3,12), (8,13,14,2,9))),
    'ribs': (
        ((-19,-1,1,2,10), (-15,-9,14,4,14), (-13,-10,21,3,14),
         (-10,-12,17,4,9), (-6,-15,16,4,13), (2,-14,10,2,8)),
        ((-15,-9,5,4,13), (-11,-14,6,4,14), (-6,-16,13,4,10),
         (2,-16,15,3,15), (9,-12,13,2,9)),
        ((-7,-15,-4,2,4), (-2,-15,5,4,13), (4,-17,11,4,13), (10,-15,14,3,9)),
        ((1,-15,9,2,10), (6,-17,12,4,10), (9,-15,16,3,14),
         (13,-12,22,2,17), (16,-7,15,4,20), (20,-3,5,2,11)),
        ((6,-15,-2,2,5), (11,-12,7,4,9), (17,-9,11,4,15), (21,-2,-1,2,9)),
        ((-12,-11,15,1,7), (-6,-14,16,2,9), (.5,-16,18.3,3,9), (3,-16,16.3,2,7), (7,-14,11,2,9)),
        ((-4,-14,12,2,6), (0,-15,15,2,6), (5,-11,19,1,6),
         (9,-13,15,2,7), (12,-9,16,1,8)),
        ((4,10,12,2,12), (7,10,14,3,13), (10,9,17,4,16), (14,6,21,2,18), (18,3,11,3,14), (22,2,1,2,8))),
    'choir': (
        ((-21,-2,1,2,18), (-14,-10,10,5,17), (-10,-14,15,3,21),
         (-8,-15.6,16.3,2.4,27), (-3,-13,8,2,18)),
        ((-11,-10,13,2,19), (-9,-15.3,15.1,2.7,19), (-6,-15,12,3,21),
         (-3,-15.5,2,3,25), (2,-12,-12,2,28)),
        ((-12,-10,12,3,23), (-8,-14.5,5,3,22), (-5,-14,-9,3,29),
         (-3,-10,-15,2,21), (2,-1,-28,3,17)),
        ((-5,-14,16,2,16), (-1,-15,14,3,21), (3,-14,8,4,16), (8,-10,-7,2,21)),
        ((2,-14,13,3,21), (6,-15,17,3,16), (9,-11,15,3,21), (11,-8,6,5,22),
         (14,-3,-5,4,23), (17,5,-12,1,27)),
        ((-14,-9,12,3,8), (-11,-15,15,2,8), (-7,-16,9,2,12),
         (-4,-15,4,2,15), (3,-14,-13,2,7)),
        ((-11,-8,12,1,8), (-6,-14,16,2,10), (-3,-15,17,2,6),
         (1,-16,12,2,8), (2,-15,4,1,7)),
        ((-2,-15,7,1,8), (2,-16,15,2,6), (4,-15,14,2,8),
         (6,-14,16,2,9), (10,-10,12,1,8)),
        ((12,3,12,4,19), (14,2,13,4,23), (17,6,11,3,19), (20,13,8,4,21), (24,16,-7,2,16))),
}


# Stone below the joint, covering the embedded metalwork where
# someone can stand over the find. The remaining crevice clears
# the birth animation: the growing blue crystal stays within radius
# 0.373 * height measured from the pivot, at every scale.
INLAY = ((-11,-2,7,10,-3), (-7,-1,9,13,-4), (-4,-.9,10,9,-2),
         (-2.9,.2,9,7.3,-1), (-2.2,1.9,9,7.2,-2), (-1,2.7,10,7.3,-1),
         (1.7,2.77,9,7.2,-2), (2.9,1,8,7.5,-2), (4,-.9,8,9,-3),
         (6.2,-.8,11,11,-4), (11,-2,4,8,-2))


def mantle(site):
    if site.name in JOINTS:
        front, back = JOINTS[site.name]
        yield Fault(site, front, -1, 1.4)
        yield Fault(site, back, 1, 2.3)
        yield Fault(site, INLAY, -1, 3.8)
        yield Fault(site, INLAY, 1, 5.2)
        for i, trace in enumerate(LEAVES[site.name]):
            yield Stratum(site, axis_of(site), trace, .46*i)


def enclosure(site):
    rng = Random('calcification/'+site.name)
    stone, nacre = [], []
    if isinstance(site, Niche):
        return fissure(site, rng)
    axis = axis_of(site)
    beds = [Stratum(site, axis, trace, rng.random()*tau) for trace in COURSES[site.name]]
    stone.extend(beds[1:])
    stone.extend(veins(site, axis, rng))
    nacre.extend(film(site, axis, rng))
    stone.extend(mantle(site))
    stone.append(beds[0])
    return stone, tuple(nacre)


def check_position(group, x, y, z):
    site = next(s for s in SITES if 'seat_'+s.name == group.name)
    if isinstance(site, Niche):
        p = complex(x+group.x, z+group.z)-site.post
        assert .49 < y < 3. and abs(p) < .96
    else:
        assert dist((x,y,z), (0.,site.floor,0.)) < .42


def grow(surface, shape, lod):
    if isinstance(shape, (Stratum, Sheet, Fault)):
        shape.grow(surface, lod)
        return
    # Small sharp ridges stay visible at a distance for an occupied socket.
    surface.grow(shape, lod, minimum=(0., .042, .042))
