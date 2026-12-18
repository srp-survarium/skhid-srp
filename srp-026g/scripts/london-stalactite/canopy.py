"""Calcite growing along the Gherkin garage soffit in both versions of London."""
from cmath import phase
from dataclasses import dataclass, replace
from itertools import pairwise
from math import ceil, cos, sin, tau
from random import Random

import boxwork
from bloom import satellite
from boxwork import inclusions as inclusions, lanterns as lanterns
from garage import DUCT, Growth, SLAB, world


# Complex coordinates are metres along / across the ventilation runs. The
# first point is a hanging mass on bare concrete. Each line traces a separate
# fold out of its lip, travelling along the clear strips between metalwork.
# Depths shorten on the way up the ramps and over the sand at the perimeter.
_SITES = (
    # A heavy rift above the west entrance splits around the stripe of metal.
    ('wgate', -26.55+1.80j, 1.53, (
        (-25.46+2.42j, -23.27+2.65j, -20.70+1.93j),
        (-25.72+1.22j, -25.05-.57j, -25.11-2.03j),
        (-27.81+1.38j, -28.53-.26j),
        (-26.10+3.46j, -25.16+4.77j),
    )),
    # Around the back of the west column, the drapery doubles back on itself.
    ('wcoil', -20.60+6.37j, 1.28, (
        (-21.24+5.25j, -22.66+5.14j, -23.97+6j, -24.59+7.86j),
        (-20.34+8j, -21.52+9.45j, -22.64+9.54j),
    )),
    # A slender spine in the gap between the parallel return ducts.
    ('rib', -14.46+8.85j, 1.56, (
        (-14.29+6.53j, -14.38+2.24j, -14.14+.52j),
        (-14.44+10.06j, -14.44+11.48j),
    )),
    # Two hooks over the north passage, following the angled stair enclosure.
    ('north', -4.70+10.10j, 1.31, (
        (-3.82+8.95j, -1.60+7.76j, -.83+6.14j),
        (-6.22+10.32j, -8.67+10.47j, -10.14+9.12j),
    )),
    # Each side of the centre aisle reaches for the other over the run.
    ('clasp', -12.26-3j, 1.58, (
        (-11.76-1.74j, -12.31+.92j, -12.12+1.91j),
        (-11.17-3.52j, -9.37-3.36j),
        (-11.30-1.23j, -9.39-.68j),
    )),
    ('center', -7.35-3.35j, 1.20, (
        (-8.59-2.94j, -9.81-2.03j),
        (-6.53-2.44j, -4.46-1.94j, -3.09-1.12j),
    )),
    ('pool', 2.24+8.50j, 1.29, (
        (1.52+7.45j, 1.69+5.76j, 1.04+5.06j),
        (2.84+9.41j, 2.54+10.66j, 1.05+11.06j),
    )),
    # Long torn lower edge over the south road. Stay outside the booth.
    ('road', 1.80-13.35j, 1.57, (
        (.08-13.17j, -3.37-13.36j, -6.08-13.04j, -7.72-11.53j),
        (3.96-13.50j, 5.18-12.14j, 4.77-8.98j),
        (1.58-14.27j, 2.27-15.04j),
    )),
    # Splayed, thicker fans on either side of the east row of pillars.
    ('roost', 13.28-8.10j, 1.61, (
        (14.57-6.73j, 16.71-7.19j, 18.88-8.04j, 20.11-9.60j),
        (13.11-9.09j, 14.21-11.48j, 12.17-11.75j),
        (12.36-7.12j, 12.38-6.48j),
    )),
    ('east', 18+1.36j, 1.51, (
        (16.15+1.93j, 13.99+1.63j, 12.02+.14j),
        (17.59+3.20j, 18.72+5.13j, 18.38+6.15j),
        (18.84+.54j, 18.48-1.76j, 16.89-3.48j, 14.20-4.25j),
    )),
    ('egate', 26+.56j, 1.20, (
        (25.01-.18j, 22.88+.48j, 21.08+1.40j),
        (27.13+.61j, 28.45-.48j, 28.91-2.09j),
    )),
    # A broken, inward-curling arch at the turn between the two ducts.
    ('vault', 4.37+1.82j, 1.61, (
        (3.41+2.87j, 1.97+3.05j, .95+2.38j),
        (3.06+1.05j, 1.35+.94j),
        (4.72+.35j, 4.10-1.08j, 4.90-3.32j, 5.09-3.89j),
    )),
)


def _folds(center, path, rng):
    """Walk a fold at irregular intervals, tightening as it pinches off."""
    points = (center, *path)
    total = sum(abs(b-a) for a, b in pairwise(points))
    step = rng.uniform(.32, .51)
    travelled = 0.
    for a, b in pairwise(points):
        along = (b-a) / abs(b-a)
        while step < abs(b-a):
            fraction = (travelled + step) / total
            yield a + step*along, along, 1 - .60*fraction
            step += rng.uniform(.52, .94) * (1 - .29*fraction)
        travelled += abs(b-a)
        step -= abs(b-a)


# Strands pass beneath the duct joints or turn across the concrete.
# Each starts with a hooked lip and frays out into narrow hanging threads.
# The shorter drops over the west cargo clear both tiers of stacked crates.
_DUCTS = {
    'wgate': (.86, -23.86-1.14j, -20.95-1.14j),
    'clasp': (.95, -15.31-5.12j, -18.44-5.12j),
    'rib': (.70, -15.45+7.82j, -15.45+10.91j),
    'pool': (.83, .19+10.48j, .19+7.20j),
    'vault': (.78, .04-1.20j, .04+1.24j),
    'roost': (.91, 15.82-5.82j, 19.54-5.82j),
}
_ARCS = {
    'center': (1.49, -1.02-.57j, -2.43-1.27j, -3.14-2.23j, -4.82-2.35j),
    'roost': (1.23, 7.75-7.02j, 7.27-8.03j, 8.54-9.82j),
    'vault': (1.19, 10.74-3.92j, 9.16-2.56j, 7.14-2.96j),
    'east': (1.35, 12.63+5.33j, 13.51+4.31j, 12.84+3.46j, 14.28+3.30j),
}


def _fringe(grow, rng, host, depth, start, *path):
    vary = rng.uniform
    for point, along, weight in _folds(start, path, rng):
        side = 1j * along
        curl = side * vary(-.19, .23)
        length = depth * weight
        # Fine beards follow the seams on metal, heavier fans on concrete.
        width = .59 if host == DUCT else 1.
        grow(point, length*vary(.58, .96), width*weight*vary(.31, .55), .46, along,
             length*curl, -.23*along*length, host=host)
        for _ in range(rng.randint(1, 3)):
            root = point + along*vary(-.22, .26) + side*vary(-.19, .19)
            grow(root, length*vary(.48, 1.07), weight*vary(.061, .147), .76, side,
                 length*(curl - .11*along), side*length*vary(-.22, .22), host=host)


# The broad shoulders have broken away at a few aisle crossings. Keep
# the mineral seams at the slab and the long, isolated blades below them.
# Coordinates in the duct frame, with the feathered radius of each break.
_BREAKS = {
    'road': ((-.67-13.23j, 1.53), (.04-15.31j, 1.29), (4.94-11.56j, 1.47)),
    'rib': ((-14.25+5.23j, 1.84), (-14.46+10.66j, 1.31)),
    'north': ((-7.73+10.45j, 1.68), (-1.88+8.05j, 1.29)),
    'pool': ((1.79+6.46j, 1.23), (2.43+10.31j, 1.03)),
    'roost': ((13.84-10.78j, 1.57), (16.88-7.29j, 1.81)),
    'east': ((14.40+1.77j, 1.52), (17.59-2.37j, 1.38)),
}


def _wear(name, point):
    return max(max(0., 1.-abs(point-p)**2/r**2)**2 for p, r in _BREAKS[name])


def groups():

    def xz(point):
        return world(point.real, point.imag)

    for name, center, depth, paths in _SITES:
        rng = Random(name)
        vary = rng.uniform
        shapes = []

        def grow(point, length, radius, aspect, axis, bend=0j, reach=0j, drop=0., *, host=SLAB):
            x, z = xz(point - center)
            shapes.append(Growth((x, host + .032 - drop, z), length, radius, aspect,
                                 phase(axis) - .356, rng.random()*tau, xz(bend), xz(reach)))

        # Pull the lip aside along the first fold. Keep a window onto the
        # membrane even at the sites with the smallest, shortest pendants.
        origin = xz(center)
        axis = paths[0][0] - center
        # Leave a sheltered collar around the bulb, exposing its widest
        # part above the terminal drop that carries the reflected light.
        open_lip = name in _BREAKS
        depth_at_lip = (.55 if open_lip else .81) * satellite(name, *origin).length
        grow(center, depth_at_lip, .71 if open_lip else .84, .81, axis,
             reach=.15*axis/abs(axis))
        # Thin the bleached leading edge over the west approach. Daylight
        # through the gaps picks out the smaller threads against the ramp.
        exposure = .74 if name == 'wgate' else 1.
        for path in paths:
            for point, along, weight in _folds(center, path, rng):
                # Broad pleats overlap along the crack. A narrow, much longer
                # blade curls out from one side, then hooks back under the lip.
                side = along * rng.choice((-1j, 1j))
                girth = weight * vary(.59, .87)
                wear = 0.
                if open_lip:
                    wear = max(_wear(name, point), 1.-abs(point-center)/1.52)
                # Weather the overlapping slab, retaining the original
                # path and the sockets of its narrower pendants below.
                grow(point, girth*(1.-.74*wear)*vary(.58, .92),
                     girth*(1.-.46*wear), vary(.50, .79), along,
                     reach=girth*vary(-.24, .24)*side)
                root = point + side*girth*vary(.16, .40)
                length = depth * weight * vary(.66, 1.07)
                radius = exposure * weight * vary(.15, .34)
                if length < .89:
                    radius *= 1.-.32*wear
                bend = length * (side*vary(.09, .26) + along*vary(-.07, .07))
                reach = length * (side*vary(-.17, .10) + along*vary(-.26, .08))
                aspect = vary(.53, .85)
                grow(root, length, radius, aspect, along, bend, reach)

                if length > .84:
                    # Fork the larger claws out of their own flanks. This
                    # section is present at both LODs that render the prong.
                    # Match the blade's flattened axis to bury the open ring.
                    t = .235
                    joint = root + 4*t*(1-t)*bend + t*reach
                    grow(joint, length*vary(.46, .74), radius*.29, aspect, along,
                         .72*bend, .72*reach + along*length*vary(.16, .35), t*length)

                # Sparse straight straws on the opposite edge catch the light
                # between larger silhouettes. Leave some pleats entirely bare.
                for _ in range(rng.choice((0, 1, 2, 2, 3))):
                    foot = point + girth*(along*vary(-.46, .46) - side*vary(.15, .56))
                    grow(foot, depth*weight**.5*vary(.36, 1.02), vary(.027, .087), .9, side,
                         side*vary(-.026, .035), along*vary(-.076, .076))

        for host, fringes in ((DUCT, _DUCTS), (SLAB, _ARCS)):
            if name in fringes:
                _fringe(grow, rng, host, *fringes[name])
        shapes.extend(_curtains(name, center))
        shapes.extend(boxwork.formations(name, *origin))
        yield name, *origin, shapes


# Straight leaks run along the rolled metal lips. On bare concrete the
# fissures bow out around the heavier curtains and the collapsed sand.
# Centre and half-span use the same local axes as _SITES. Heights are the
# host surfaces, followed by bow across the run and maximum hanging length.
_RIFTS = {
    'wgate': (DUCT, -22-1.31j, 1.77, .05, 1.02),
    'center': (DUCT, -2.2-5.24j, 1.72, -.05, 1.09),
    'egate': (SLAB, 21-1.2j, 2.31, .026, 1.39),
}
_SEEPS = {
    'wgate': ((SLAB, -27.82+2.35j, .53+2.34j, -.34, 1.16),
              (SLAB, -23.23+1.5j, 1.08+1.95j, .49, 1.45)),
    'wcoil': ((SLAB, -22.27+7.61j, 2.41-.56j, .64, 1.36),
              (DUCT, -15.68+3.44j, .06+2.04j, .07, .96)),
    'rib': ((DUCT, -13.27+8.99j, .04+2.22j, .09, 1.03),
            (SLAB, -16.96+10.18j, .85+.32j, -.27, 1.04),
            (DUCT, -13.13+13.19j, .03+1.11j, -.09, .66)),
    'north': ((SLAB, -9.98+13.05j, 2.38+.55j, -.36, 1.43),
              (SLAB, -1.84+9.91j, 1.15-.79j, .17, 1.48)),
    'clasp': ((DUCT, -13.45-2.37j, .03+1.28j, -.04, 1.02),
              (SLAB, -10.5-2.33j, 1.72+1.33j, .63, 1.5),
              (DUCT, -16.64-5.13j, 1.49+.04j, -.05, .96)),
    'center': ((DUCT, -8.45-5.14j, 2.59-.05j, .04, 1.07),
               (SLAB, -4.85-3.16j, 1.69+.55j, -.12, 1.46)),
    'pool': ((DUCT, 6.33+8.51j, .03+2.28j, .04, 1.06),
             (DUCT, 4.36+8.3j, .02+1.48j, -.08, .85),
             (DUCT, .28+10.53j, .08+1.13j, -.05, .6)),
    'road': ((SLAB, -4.06-14.9j, 2.97+.54j, -.43, 1.42),
             (SLAB, .66-15.31j, 1.23+1.59j, .75, 1.58),
             (DUCT, -6.79-6.92j, 1.92-.04j, .03, .89),
             (DUCT, 5.94-17.32j, -.12+1.48j, -.08, .66)),
    'roost': ((DUCT, 6.02-11.27j, .06+2.85j, -.13, 1.05),
              (DUCT, 9.71-5.83j, 1.31-.04j, -.03, 1.09),
              (SLAB, 12.35-8.73j, 1.19-2.19j, .33, 1.43)),
    'east': ((SLAB, 16.65-.97j, .77+2.89j, -.86, 1.52),
             (DUCT, 18.99-5.69j, 1.85-.04j, .05, .96),
             (SLAB, 13.32+2.13j, -.64+1.36j, -.31, 1.52),
             (SLAB, 10.74+7.82j, -.39+1.22j, .22, 1.33)),
    'egate': ((SLAB, 25.98+.06j, .92+1.62j, -.43, 1.06),
              (SLAB, 26.39-2.41j, 1.26-.44j, .09, .73)),
    'vault': ((DUCT, 2.08+4.18j, 1.18-.02j, -.05, 1.06),
              (DUCT, 6.29+.17j, .05+2.49j, .1, 1.07),
              (SLAB, 3.84-.38j, .78+2.91j, -.47, 1.51),
              (SLAB, 7.62+3.16j, .02+1.22j, -.04, 1.14),
              (DUCT, .09-.17j, .08+1.23j, -.1, 1.02)),
}


def rifts():
    """World origins of the illuminated seams along the local duct axis."""
    for name, (y, point, *_) in _RIFTS.items():
        x, z = world(point.real, point.imag)
        yield name, x, y, z


@dataclass(frozen=True)
class Curtain:
    center: complex
    span: complex
    side: complex
    host: float
    bow: float
    depth: float
    seed: float

    def section(self, t):
        # The folded skirt narrows and sinks back into the host at each end.
        wave = sin(t*tau*.5)
        offset = self.bow*wave + .066*sin(16*t + self.seed) + .038*cos(24*t - self.seed)
        p = self.center + self.span*(2*t-1) + self.side*offset
        width = .024 + (.092 + .072*self.depth)*wave*(1 + .26*cos(17*t + self.seed))
        depth = .24*self.depth*wave*(.72 + .24*cos(35*t - self.seed) + .14*sin(94*t))
        return p, width, depth

    def drape(self, surface, lod):
        # A scalloped cross section, pleated and undercut along the crack.
        profile = ((1., 0.), (.61, .57), (.44, .39), (.29, .66), (.12, 1.),
                   (-.16, .59), (-.61, .86), (-.83, .39), (-1., 0.))
        if lod:
            profile = ((1., 0.), (.34, .91), (-.52, .68), (-1., 0.))
        count = ceil(abs(self.span)*(17, 11, 6)[lod])
        rings, lengths = [], []
        for i in range(count+1):
            t = i/count
            p, width, depth = self.section(t)
            # A shallow film follows a metal seam. Keep the hanging
            # straws long even where the crust is thin.
            if self.host == DUCT:
                depth *= .67
            # A fold of cast stone rolls back on one side of the wetted
            # seam. The opposite one decays into a much shallower ledge.
            lead = self.seed+9*t+.86*sin(17*t+self.seed)
            spill = .5+.5*cos(lead)
            shear = .10*sin(lead*2.7)+.09*cos(1.7*lead)
            ring = []
            for u, v in profile:
                point = p+self.side*width*(u+shear*(1-u*u))
                bead = max(0., cos(5*lead-3*u))**4
                fault = .51*max(0., sin(22*t+2.7*u-self.seed))**5
                layer = (1.+.19*bead-fault)*(.89+.33*spill*u+.12*cos(5*u+lead))
                y = self.host+.026-v*(.008+depth*layer)
                ring.append((point.real, y, point.imag))
            rings.append(ring)
            lengths.append((t, width))
        surface.rings(rings, lengths, self.seed, .18, abs(self.span)*2,
                      profile_uv=surface.stone_uv(rings, self.seed, .56))

    def drops(self, rng):
        # Thin mineral straws drawn out by gravity. At the fattest folds
        # several fine drips share a swollen collar, with bare spans between.
        vary = rng.uniform
        run = abs(self.span)*2
        d = vary(.09, .27)
        while d < run - .12:
            p, width, depth = self.section(d/run)
            length = min(self.depth, depth*vary(2.1, 5.3) + .11)
            origin = p + self.side*width*vary(-.37, .4)
            count = rng.randint(2, 5)
            for i in range(count):
                point = origin + self.side*vary(-.09, .09) + self.span/run*i*vary(.061, .147)
                if i == 0:
                    radius = vary(.049, .117)
                    drop = length
                else:
                    radius = vary(.012, .044)
                    drop = length*vary(.34, .94)
                seed = rng.random()*tau
                yield Straw(point, self.host, drop, radius, seed)
                # A hairline soda straw shares the collar of a heavy drip.
                # It hangs free where the shoulders of the drip narrow.
                if radius > .094 and length > .54:
                    thread = point + self.side*radius*complex(cos(seed), sin(seed))
                    yield Straw(thread, self.host, length*(.8 + .17*sin(seed)), .015, seed + .6)
            d += vary(.18, .54)


@dataclass(frozen=True)
class Straw:
    point: complex
    host: float
    length: float
    radius: float
    seed: float

    def drape(self, surface, lod):
        # Keep the longer fine filaments in silhouette when stepping back.
        if self.radius*self.length < (0., .028, .077)[lod]:
            return
        if self.radius < .029 or lod == 2:
            sides = 3
        else:
            sides = 5 if self.radius > .07 and lod == 0 else 4
        profile = [(0., 1.), (.22, .62), (.73, .28), (1., .09)]
        if not lod and self.radius > .06:
            # The film travels down one side of the shaft. Its last lip
            # is chipped back diagonally, leaving a short wet projection.
            sides = 7 if self.radius > .092 else 6
            turn = .36+.076*sin(self.seed)
            lip = .12+.077*cos(3*self.seed)
            profile = [(0., 1.), (.17, .67), (turn, .41), (turn+.069, .49),
                       (.64, .27), (.934, .162), (1., lip)]
        if lod == 2 or (self.length < .33 and self.radius < .045):
            profile = [profile[0], profile[1], profile[-1]]
        rings = []
        for t, size in profile:
            ring = []
            p = self.point + self.radius*t*complex(.77*sin(t*4 + self.seed), .55*cos(self.seed))
            y = self.host + .026 - self.length*t
            for i in range(sides):
                a = self.seed + tau*i/sides
                rib = max(0., cos(a+2.1*self.seed+.63*sin(4*t)))**5
                width = self.radius*size*(.92+.19*cos(3*a+t)+.28*rib)
                q = p + width*complex(cos(a), sin(a))
                chip = min(.042*self.length, .31*self.radius)*(.5-.5*cos(a-self.seed))
                ring.append((q.real, y+chip*t**6, q.imag))
            rings.append(ring)
        layout = surface.stone_uv(rings, self.seed, .56)
        if not lod and self.radius < .045:
            surface.spire(rings, profile, self.seed, self.radius, self.length, -1, layout)
        else:
            surface.rings(rings, profile, self.seed, self.radius, self.length, profile_uv=layout)


def _curtains(name, center):
    def local(point):
        return complex(*world(point.real, point.imag))

    rng = Random('sinter/' + name)
    sites = _SEEPS[name]
    if name in _RIFTS:
        sites = (*sites, _RIFTS[name])
    for host, point, span, bow, depth in sites:
        side = 1j*span / abs(span)
        fold = Curtain(local(point-center), local(span), local(side), host, bow, depth, rng.random()*tau)
        yield fold
        for straw in fold.drops(rng):
            if name in _BREAKS:
                # Only a few straws survive under the old gaps. The
                # exposed mineral ridge still runs through the opening.
                wear = _wear(name, center+straw.point/local(1.))
                if wear > .53 and straw.radius < .035:
                    continue
                if wear:
                    straw = replace(straw, length=straw.length*(1.-.54*wear),
                                    radius=straw.radius*(1.-.29*wear))
            yield straw


def grow(surface, shape, lod):
    if isinstance(shape, Growth):
        surface.grow(shape, lod)
    else:
        shape.drape(surface, lod)
