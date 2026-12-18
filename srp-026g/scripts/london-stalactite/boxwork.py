"""Calcite fracture casts and splintering gypsum over the outer sand banks."""
from cmath import rect
from dataclasses import dataclass
from math import ceil, cos, sin, tau
from random import Random

from garage import SLAB, world
from lamina import seam


# Surveyed along the ventilation runs. The deepest crystal at each fracture
# carries a little liquid in its split tip. The point is its lower extremity.
# Shortening the western blades is important here. Sand rises to meet the
# ceiling on the far side of the light fitting by column 35.
_TOP = SLAB + .028
_LEAKS = {
    'clasp': ('frost35', -16.5-9.48j, .48),
    'center': ('chimes', -4.1-9.1j, 1.58),
    'rib': ('fan', -15.15+13.3j, 1.21),
    'roost': ('spire', 15.16-8.8j, 1.59),
    'east': ('rake', 10.36+6.9j, 1.48),
    'wgate': ('salt', -23.4-3.23j, 1.21),
    'road': ('spray', 1.73-17.33j, 1.53),
}


def _world(p):
    return complex(*world(p.real, p.imag))


def lanterns():
    for label, point, depth in _LEAKS.values():
        p = _world(point)
        yield label, p.real, _TOP-depth, p.imag


@dataclass(frozen=True)
class Fin:
    """A pair of steep planes meeting in an undercut, serrated keel."""
    center: complex
    span: complex
    depth: float
    seed: float
    breaches: tuple[tuple[float, float, float], ...] = ()

    def drape(self, mesh, lod):
        side = 1j*self.span/abs(self.span)
        count = ceil(abs(self.span)*(15, 10, 5)[lod])
        rim = ((1., 0.), (.46, .38), (.21, .94), (.03, 1.), (-.24, .69), (-1., 0.))
        if lod:
            rim = ((1., 0.), (.21, .94), (-.24, .69), (-1., 0.))
        rings, profile = [], []
        for i in range(count+1):
            t = i/count
            s = self.seed
            lip = sin(t*tau*.5)**.59
            p = self.center + self.span*(2*t-1)
            p += side*(.047*sin(8*t+s) + .022*sin(23*t-s))
            height = .011 + self.depth*lip*(.76 + .14*cos(22*t+s) + .1*sin(57*t-s))
            width = (.041 + .115*self.depth)*(.71 + .21*sin(19*t+s))
            if self.breaches:
                # Weather the lower lip in large, uneven bites. Paired
                # hollows open into the next fracture at different angles.
                notch = max(amount*max(0., 1.-((t-at)/radius)**2)**1.6
                            for at, radius, amount in self.breaches)
                notch *= .91+.09*sin(42*t+s)
                height *= (1.-notch)*(.92+.08*cos(s+11*t))
                width *= .92-.54*notch
            lean = .21*sin(s)*height
            ring = []
            for u, v in rim:
                q = p + side*(u*width + v*lean)
                if self.breaches:
                    # Wind the keel beneath the firm rim. Eroding just
                    # one face leaves an occasional narrow hanging spur.
                    q += side*width*v*.29*sin(11*t+2*u+s)
                    v *= 1.-.33*max(0., sin(22*t+5*u-s))**3
                ring.append((q.real, _TOP-height*v, q.imag))
            rings.append(ring)
            profile.append((t, width))
        mesh.rings(rings, profile, self.seed, .21, abs(self.span)*2, crosswise=True,
                   profile_uv=mesh.stone_uv(rings, self.seed, .64))


# Fracture sets cross at different angles, breaking into shorter offsets at
# the far end. Leave an open strip at v=-11 for the stock suspended fixture.
_FINS = {
    'clasp': (
        (-14.73-9.76j, .95-.53j, .58),
        (-14.99-9.54j, -.34-1.42j, .74),
        (-14.74-8.97j, .48-.88j, .79),
        (-15.54-9.17j, -.5-.72j, .53),
        (-16.45-8.72j, -.19-1.83j, .39),
        (-17.16-8.87j, .44-1.69j, .28),
        (-17.18-7.03j, 1.51-.88j, .61),
        (-16.13-8.49j, .99+.24j, .43),
        (-16.32-9.31j, 1.17+.39j, .32),
        (-16.25-9.88j, .68-.41j, .27),
        (-16.15-10.63j, 1.09+.26j, .22),
        (-15.35-11.56j, 1.36-.36j, .19),
        (-15.90-11.71j, -.06-.55j, .12),
        (-14.83-12.14j, .17-.84j, .20),
        (-13.82-10.58j, .37-2.84j, .34),
        (-13.98-8.36j, 1.69-.58j, .53),
        (-13.21-9.84j, 1.28+.37j, .38),
        (-12.52-9.24j, .42-1.21j, .55)),
    'center': (
        (-7.15-8.55j, 3.18-.64j, 1.35),
        (-4.65-9.28j, 1.66+.23j, 1.18),
        (-4.02-10.1j, .55-2.35j, 1.09),
        (-5.06-9.76j, .11-1.61j, .92),
        (-2.03-10.63j, 2.92-.98j, .78),
        (-1.47-10.25j, 1.82-.24j, .95)),
    'road': (
        (-3.13-17.13j, 2.5+.34j, .87),
        (-1.86-17.74j, .42+1.93j, 1.14),
        (.22-17.43j, 2.25-.52j, 1.07),
        (2.54-17.42j, 2.26+1.04j, .96),
        (3.75-17.26j, .22+2.28j, .7)),
    'wgate': (
        (-22.74-3.66j, 2.14-.97j, .94),
        (-23.34-3.53j, 2.12-.33j, .78),
        (-23.02-3.25j, .24+1.39j, 1.12),
        (-21.99-3.86j, .46+1.36j, .86)),
}


# Fraction along each half-buried fin, half-run of the break and loss of
# depth. On the south road the high slot frames the glint under the dry
# side of the beam. Leave the other side ragged over the bank.
_BREACHES = {
    -3.13-17.13j: ((.28, .18, .66), (.74, .22, .89)),
    -1.86-17.74j: ((.30, .24, .45), (.70, .29, .96)),
    .22-17.43j: ((.19, .16, .79), (.48, .23, .95), (.78, .09, .64)),
    2.54-17.42j: ((.33, .24, .84), (.71, .15, .55)),
    3.75-17.26j: ((.58, .26, .86),),
}


@dataclass(frozen=True)
class Splinter:
    root: complex
    top: float
    depth: float
    sweep: complex
    width: float
    seed: float
    last_lod: int

    def drape(self, mesh, lod):
        if lod <= self.last_lod:
            self._cut(mesh, lod, None)

    def grow(self, mesh, lod):
        if lod <= self.last_lod:
            self._cut(mesh, lod, self.seed/tau)

    def _cut(self, mesh, lod, wrap):
        # Flattened rhombic prism. The shoulder survives at a distance for
        # the small sprays growing out of it. The last facet is very steep.
        profile = [(0., .83), (.32, 1.), (.69, .58), (.84, .45), (1., .042)]
        if lod or self.width < .055:
            profile = [profile[0], profile[2], profile[-1]]
        axis = rect(self.width, self.seed)
        rings = []
        for t, r in profile:
            p = self.root + self.sweep*t
            a = axis*r*rect(1., .28*sin(self.seed)*t)
            ring = []
            for face in (1., .49j, -.78, -.57j):
                q = p + a*face
                ring.append((q.real, self.top-self.depth*t, q.imag))
            rings.append(ring)
        uv = mesh.stone_uv(rings, self.seed, .56) if wrap is None else None
        if not lod and uv is not None and self.width < .055:
            mesh.spire(rings, profile, self.seed, self.width, self.depth, -1, uv)
        else:
            mesh.rings(rings, profile, self.seed, self.width, self.depth, wrap=wrap, profile_uv=uv)


class Keel(Splinter):
    """A split outer blade wrapping one side of the much finer crystals."""

    def drape(self, mesh, lod):
        # Two raised facets converge at the long point, with the opposite
        # face broken back higher up. Keep the centreline through the last
        # offshoot embedded even at the coarsest detail level.
        s = self.seed
        shoulder = .26+.06*sin(s)
        profile = ((0., .86), (shoulder, .91), (.54, .56),
                   (.69, .49), (.82, .29), (1., .037))
        facets = (1.+.01j, .37+.48j, -.15+.30j, -.77+.13j,
                  -.49-.39j, .12-.62j, .72-.34j)
        if lod or self.width < .090:
            profile = (profile[0], profile[1], profile[3], profile[-1])
            facets = (facets[0], facets[1], facets[3], facets[5])
        rings = []
        for t, r in profile:
            axis = rect(self.width*r, s+.19*sin(4*t+s))
            ring = []
            for f in facets:
                nick = max(0., 1.-abs(t-.82)/.13)
                station = t-.094*(.5+.5*f.real)*nick
                p = self.root + self.sweep*station
                p += axis*f*(.91+.084*cos(9*t+s+4*f.imag))
                ring.append((p.real, self.top-self.depth*station, p.imag))
            rings.append(ring)
        mesh.rings(rings, profile, s, self.width, self.depth,
                   profile_uv=mesh.stone_uv(rings, s, .56))


# Dense crystal brushes with strongly directional sweep. The first pair
# rake sideways in the west. A central row follows the open joins between
# benches, then becomes broad, splayed fans on the other side of the lift.
# Centres and half spans are in the same duct basis as the fracture sets.
_SPRAYS = {
    'clasp': ((-16.5-9.48j, -.05-1.20j, .45, .35, 7),
              (-16.4-9.22j, 1.11+.45j, .37, .55, 6),
              (-14.15-9.33j, 1.68+.62j, .72, .46, 7),
              (-14.98-9.38j, .27+.76j, .82, .67, 9),
              (-15.24-10.14j, 1.51-.25j, .46, .42, 7)),
    'wgate': ((-23.4-3.23j, 2.17-.9j, 1.21, .38, 9),
              (-19.64+2.54j, -1.34+.1j, 1.74, .34, 9),
              (-19.88-.77j, .7+1.02j, 1.58, .48, 7)),
    'wcoil': ((-23.29+8.97j, 1.84+.75j, .98, .36, 7),),
    'rib': ((-15.15+13.30j, 2.48+.38j, 1.21, .64, 10),
            (-17.63+14.42j, 1.17+.55j, .50, .33, 7)),
    'north': ((-5.58+12.91j, 2.52-.08j, 1.45, .46, 8),),
    'center': ((-4.1-9.1j, 3.64-.48j, 1.58, .24, 11),),
    'vault': ((2.42-4.29j, 2.25+1.68j, 1.58, .30, 8),),
    'road': ((1.73-17.33j, 2.52+.8j, 1.53, .59, 10),
             (6.97-17.05j, .51-.95j, .96, .55, 8)),
    'roost': ((15.16-8.80j, 2.12-.94j, 1.59, .54, 10),),
    'east': ((10.36+6.90j, 2.19-1.43j, 1.48, .79, 10),),
    'egate': ((22.82+2.14j, 1.79+.72j, 1.39, .44, 7),),
}


def _crystals(name, origin):
    rng = Random('gypsum/' + name)
    vary = rng.uniform
    open_fan = name in ('road', 'rib', 'north', 'roost', 'east')
    for center, span, depth, rake, count in _SPRAYS.get(name, ()):
        side = 1j*span/abs(span)
        for i in range(count):
            t = (i+vary(.04, .94))/count*2-1
            base = center + t*span + side*vary(-.25, .25)
            drop = depth*(1-.41*abs(t))*vary(.71, 1.04)
            sweep = side*rake*drop*vary(-.71, .91)
            lit = name in _LEAKS and center == _LEAKS[name][1] and i == count//2
            if lit:
                _, tip, drop = _LEAKS[name]
                base = tip - sweep
            root = _world(base)-origin
            reach = _world(sweep)
            width = drop*vary(.092, .19)
            blade = Keel if open_fan else Splinter
            yield False, blade(root, _TOP, drop*.947, reach*.947, width, rng.random()*tau, 2)

            # Begin each offshoot inside the parent. Shorter lateral blades
            # cluster near the shoulder like feathers, leaving a free point.
            for j in range(rng.randint(10, 17)):
                start = vary(.09, .64)
                p = root + start*reach
                y = _TOP - start*drop
                length = (1-start)*drop*vary(.32, .98)
                fling = rect(length*rake*vary(.48, 1.69), j*2.4 + t)
                if name in ('east', 'roost'):
                    # The eastern fans grow flat in the plane of the split.
                    local = fling/_world(side)
                    fling = _world(side)*complex(local.real, local.imag*.18)
                elif name in ('center', 'vault'):
                    # Tubular straws hang almost straight over the aisle.
                    fling *= .43
                    length *= 1.19
                vector = reach*length/drop + fling
                radius = width*vary(.12, .56)
                level = 2 if j < 2 else 1 if j < 7 else 0
                glow = name in _LEAKS and j in (0, 3, 10) and (lit or rng.random() < .32)
                seed = rng.random()*tau
                if open_fan and not glow:
                    # Successive shoulders shed different sides of their
                    # fan. Preserve the buried joint and every emitting
                    # crystal, including its original seed and position.
                    grain = cos(4.6*i+1.3*t)
                    if j > 1 and cos(seed+3*t) < .44+.36*grain:
                        continue
                    vector = reach*length/drop + fling*(.39+.22*grain)
                    radius *= .69+.13*sin(seed+t)
                yield glow, Splinter(p, y, length, vector, radius, seed, level)
            if lit:
                yield True, Splinter(root + .68*reach, _TOP-.68*drop, .32*drop, .32*reach,
                                    .47*width, rng.random()*tau, 2)


# The cold vent cuts the laminae in two. The innermost plates straddle
# the beam's origin at u=-16.50, v=-9.48. The next pair curl out from the
# post toward the duct. The last, steeper pair bury the suspension rail,
# following its 1:52 slope over the dune. Keep the low edge tightly around
# the original metal (v=-10.98..-11.00, lowest glass at y=3.874).
_PLATES = {
    'clasp': (
        (-17.14-8.20j, -15.94-10.23j, -.23, .48, .54, .037),
        (-16.95-8.14j, -15.22-10.36j, -.16, .43, .49, .021),
        (-17.08-8.64j, -14.09-9.47j, .37, .44, .54, .017),
        (-16.76-7.92j, -14.37-8.92j, .39, .52, .69, .024),
        (-17.05-9.51j, -15.22-10.77j, .32, .33, .39, .015),
        (-17.10-10.77j, -14.72-10.37j, -.25, .43, .30, .014),
        (-17.22-11.09j, -15.36-11.12j, -.02, .10, .809, .013),
        (-17.22-10.86j, -15.38-10.90j, .013, .12, .819, .018),
        (-15.80-10.98j, -14.77-11.04j, -.032, .23, .72, .011)),
    'north': (
        (-7.92+12.57j, -3.68+11.15j, -.53, .59, 1.53, .020),
        (-6.22+12.98j, -2.53+11.56j, .34, .51, 1.21, .018)),
    'road': (
        (6.59-18.42j, 5.41-15.69j, -.39, .48, 1.24, .024),
        (6.72-18.53j, 4.93-16.49j, .13, .32, 1.05, .015)),
}


@dataclass(frozen=True)
class Plate:
    start: complex
    end: complex
    bow: float
    width: float
    depth: float
    vein: float
    seed: float

    def sections(self, lod):
        span = self.end - self.start
        side = 1j*span/abs(span)
        n = ceil(abs(span)*(11, 8, 5)[lod])
        for i in range(n+1):
            t = i/n
            s = self.seed
            arch = sin(t*tau*.5)
            bend = (self.bow + .048*sin(13*t+s) + .022*sin(41*t-s))*arch
            p = self.start + t*span + side*bend
            # A thin, torn skirt is backed by a much heavier tilted plate.
            depth = self.depth*min(1., 3.8*arch)*(.97 + .045*sin(23*t+s) + .034*cos(43*t-s))
            width = self.width*(.41 + .56*arch)*(.85 + .21*sin(32*t+s) + .09*cos(57*t))
            y = _TOP-.011-depth
            yield t, p, y, side*width

    def drape(self, mesh, lod):
        profile = [(1., 0.), (.72, .51), (.36, .69), (.21, .93), (.0, 1.),
                   (-.28, .84), (-.54, .81), (-.73, .41), (-1., 0.)]
        if lod:
            profile = profile[::2]
        rings, sizes = [], []
        for t, p, y, side in self.sections(lod):
            rim = []
            for u, v in profile:
                q = p + side*u
                undulation = .09*v*abs(u)*cos(self.seed+24*t+6*u)
                rim.append((q.real, _TOP+(y-_TOP)*(v+undulation), q.imag))
            rings.append(rim)
            sizes.append((t, abs(side)))
        mesh.rings(rings, sizes, self.seed, self.width, abs(self.end-self.start), crosswise=True,
                   profile_uv=mesh.stone_uv(rings, self.seed))

    def grow(self, mesh, lod):
        # Slice the exposed keel at the same samples as the stone, even
        # on the coarse silhouette, so no thread hangs free in the air.
        trace = [(p, y) for t, p, y, _ in self.sections(lod) if .12 < t < .86]
        seam(mesh, trace, self.vein, self.seed)


@dataclass(frozen=True)
class Rind:
    """Thin accretion underneath the recessed glass on the sand bank."""
    origin: complex

    def sections(self, lod):
        # The glass sits at y=3.874 and projects only 63 mm below its
        # housing. Roll the growth back up into the housing at each end.
        a = _world(-17.05-10.976j)-self.origin
        span = _world(1.50-.028j)
        side = 1j*span/abs(span)
        n = (24, 17, 11)[lod]
        for i in range(n+1):
            t = i/n
            p = a + t*span
            lip = min(1., 12*t, 12*(1-t))
            width = (.133 + .011*sin(11*t) + .01*cos(29*t) + .007*sin(51*t))*(.63 + .37*lip)
            y = 3.952 - lip*(.09 + .004*cos(29*t))
            split = .38*sin(7*t) + .16*cos(17*t) + .057*sin(71*t)
            yield t, p, y, side*width, split

    def drape(self, mesh, lod):
        rings, sizes = [], []
        for t, p, y, side, split in self.sections(lod):
            rim = []
            for u, h in ((1.24, .148), (1., .042), (.74, .007), (split, 0.),
                         (-.68, .01), (-1.13, .065), (-1.08, .163)):
                q = p+side*u
                rim.append((q.real, y+h, q.imag))
            rings.append(rim)
            sizes.append((t, abs(side)))
        mesh.rings(rings, sizes, 3.77, .12, 1.5, crosswise=True,
                   profile_uv=mesh.stone_uv(rings, 3.77))

    def grow(self, mesh, lod):
        edge = [(p+side*split, y) for t, p, y, side, split in self.sections(lod) if .17 < t < .82]
        seam(mesh, edge, .008, 1.72)


# Fractures spread away from the aperture, in the nearly vertical face
# over the dune. Keep the ripped edge clear of the glass lip underneath.
# Reverse the last two ledges to carry the split round onto the back.
_FAULTS = (
    (-17.12, -15.44, 4.46, 4.07, .19, .026),
    (-16.39, -14.84, 4.16, 4.48, .17, .016),
    (-17.26, -16.14, 4.09, 4.23, .14, .011),
    (-15.62, -16.83, 4.32, 4.06, .16, .014),
    (-14.97, -15.76, 4.09, 4.42, .11, .012),
)


@dataclass(frozen=True)
class Scarp:
    origin: complex
    start: float
    end: float
    start_height: float
    end_height: float
    reach: float
    vein: float
    seed: float

    def sections(self, lod):
        side = _world(1j if self.end > self.start else -1j)
        n = ceil(abs(self.end-self.start)*(16, 12, 8)[lod])
        for i in range(n+1):
            t = i/n
            u = self.start + t*(self.end-self.start)
            p = _world(complex(u, -10.99-.019*(u+16.3)))-self.origin
            wave = sin(t*tau*.5)**.56
            s = self.seed
            bulge = .144 + self.reach*(.82 + .25*sin(14*t+s) + .21*cos(33*t-s))
            height = self.start_height + (self.end_height-self.start_height)*t
            tear = .061*sin(10*t+s) + .038*cos(21*t-s) + .034*sin(47*t+s)
            yield t, p + side*bulge*wave, height + wave*tear, side, wave

    def drape(self, mesh, lod):
        # The outer corner is the bright seam. Overhang it with a much
        # steeper upper lip, which breaks into uneven flutes along the cut.
        rings, sizes = [], []
        for t, p, y, side, wave in self.sections(lod):
            rim = []
            lip = .116 + .057*sin(24*t+self.seed) + .042*cos(32*t)
            profile = ((-.38, .20), (-.18, .19), (-.053, .108), (.014, .031),
                       (0., 0.), (-.048, -.51*lip), (-.135, -lip), (-.39, -.12))
            for u, h in profile:
                q = p+side*u*(.06 + .94*wave)
                rim.append((q.real, max(3.887, y+h*(.12 + .88*wave)), q.imag))
            rings.append(rim)
            sizes.append((t, wave))
        start = len(mesh.points)
        mesh.rings(rings, sizes, self.seed, self.reach, abs(self.end-self.start),
                   crosswise=True, profile_uv=mesh.stone_uv(rings, self.seed))
        for i in range(1, len(rings[0])-1):
            mesh.indices.extend((start, start+i+1, start+i))

    def grow(self, mesh, lod):
        trace = [(p, y) for t, p, y, *_ in self.sections(lod) if .07 < t < .92]
        seam(mesh, trace, self.vein, self.seed)


def _plates(name, origin):
    if name == 'clasp':
        yield Rind(origin)
        for i, fault in enumerate(_FAULTS):
            yield Scarp(origin, *fault, i*1.41)
    rng = Random('shelves/' + name)
    for a, b, *profile in _PLATES.get(name, ()):
        yield Plate(_world(a)-origin, _world(b)-origin, *profile, rng.random()*tau)


def _split(origin):
    # Split the leaking tip into two luminous cleavage faces. The thick
    # shoulders meet the slab; only the narrow chisels reach the beam.
    _, tip, _ = _LEAKS['clasp']
    vent = _world(tip)-origin
    rng = Random('frost35')
    r = rng.uniform
    for i in range(13):
        a = i*2.4
        spoke = rect(1., a)
        p = vent + spoke*r(.16, .37)
        reach = vent + spoke*r(.062, .20)-p
        depth = r(.47, .594)
        yield False, Splinter(p, _TOP, depth, reach, r(.082, .154), a, 2)
        for j in range(5):
            f = r(.32, .64)
            d = r(.39, .61)-depth*f
            axis = spoke*rect(r(.02, .108), r(-.98, 1.10))
            yield j == 0, Splinter(p+f*reach, _TOP-depth*f, d, axis, r(.013, .055), a, 1)
    for sign in (-1, 1):
        p = vent + (.043+.034j)*sign
        yield True, Splinter(p, 4.44, .267, -.015j*sign, .089, 2.26, 2)

    # Fragments peel down over the ends of the old metal rail. Its centre
    # stays bare between them, leaving a dark break in the bright seam.
    for u, v, rake in ((-15.13, -11.03, .15), (-15.52, -10.94, -.13),
                       (-16.81, -10.86, .073), (-15.68, -11.10, -.15)):
        for j in range(11):
            a = r(-.14, .14)
            p = _world(complex(u+a, v))-origin
            d = r(.17, .453) - .56*abs(a)
            sweep = _world(complex(rake+r(-.06, .063), r(-.14, .14)))
            width = r(.034, .102)
            yield j == 4, Splinter(p, 4.31, d, sweep, width, r(0., tau), 2 if j < 5 else 0)


def formations(name, x, z):
    origin = complex(x, z)
    rng = Random('boxwork/' + name)
    yield from _plates(name, origin)
    if name == 'clasp':
        yield from (blade for lit, blade in _split(origin) if not lit)
    for center, span, depth in _FINS.get(name, ()):
        yield Fin(_world(center)-origin, _world(span), depth, rng.random()*tau,
                  _BREACHES.get(center, ()))
    for lit, shape in _crystals(name, origin):
        if not lit:
            yield shape


def inclusions(name, x, z):
    yield from _plates(name, complex(x, z))
    if name == 'clasp':
        yield from (blade for lit, blade in _split(complex(x, z)) if lit)
    for lit, shape in _crystals(name, complex(x, z)):
        if lit:
            yield shape
