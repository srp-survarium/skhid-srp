"""Fluted limestone mantles, drip curtains and pendant organ pipes."""
from cmath import rect
from dataclasses import dataclass, replace
from math import ceil, cos, dist, pi, sin, tau
from random import Random

from colonies import BEARING, COLONIES
import escarpment
from walls import SEAMS

# The upper edge is embedded in the concrete without piercing the road.
TOP = 4.753
PANELS = {'organ_passage': 'seam_passage', 'organ_lift': 'seam_south',
          'organ_gate': 'seam_ramp'}

# These are the brows of the three high sand banks in the native garage.
# Keep the space directly above each narrow way open to a standing player.
BROWS = ((-24.61+16.73j, 2.19), (-24.69+15.99j, 2.33), (9.47-20.16j, 1.64),
         (2.64+15.13j, 2.47), (7.64+11.11j, 1.43), (-14.69-11.39j, 1.64))


def over_bank(shape, origin):
    if isinstance(shape, Pipe):
        for brow, level in BROWS:
            if abs(origin+shape.root-brow) < .45+1.4*max(shape.width, shape.thickness):
                shape = replace(shape, drop=min(shape.drop, TOP-level-1.91))
    return shape


def xyz(p, y):
    return p.real, y, p.imag


def needle(mesh, rings, profile, seed, width, length):
    """Finish an almost closed throat with a single vertex at its centre."""
    # The tip radius is under five percent of the widest section.
    # Preserve the last irregular shoulder. Continue the individual flutes
    # to the same point instead of laying a tiny disk between their tips.
    mesh.spire(rings, profile, seed, width, length, -1, mesh.stone_uv(rings, seed, .56))


def straw(mesh, rings, seed):
    """Run the finest triangular straws straight from the joint to the tip."""
    from make_pack import cross, difference, unit
    ring = rings[0]
    tip = tuple(sum(axis)/3 for axis in zip(*rings[-1], strict=True))
    mapping = mesh.stone_uv(rings, seed, .56)
    start = len(mesh.points)
    for i, uv in enumerate(mapping[0]):
        k = i % 3
        across = unit(difference(ring[(k+1)%3], ring[k-1]))
        normal = unit(cross(across, difference(tip, ring[k])))
        mesh.vertex(ring[k], normal, across, unit(cross(normal, across)), uv)
    mesh.vertex(tip, (0.,-1.,0.), (1.,0.,0.), (0.,0.,1.), mapping[-1][1])
    for i in range(3):
        mesh.indices.extend((start+i, start+i+1, start+4))


@dataclass(frozen=True)
class Pipe:
    """A scalloped blade thickened by successive films of water."""
    root: complex
    axis: complex
    width: float
    thickness: float
    drop: float
    seed: float
    top: float = TOP

    def grow(self, mesh, lod):
        if self.width < (0., .119, .204)[lod]:
            return
        # A break exposes a chipped tube. Intact tips have a very different
        # profile, with one final heavy bead over a tapering spine.
        seed = self.seed
        broken = self.width > .134 and cos(4*seed+.7) > .27
        neck = .43+.107*sin(3*seed)
        lip = .17+.063*sin(seed*5) if broken else .042
        sides = (7, 5, 4)[lod]
        if self.width < .086:
            profile = ((0., 1.), (.68, .47), (1., lip))
            sides = 3 if self.width < .047 else 4
        elif lod:
            profile = ((0., 1.), (neck, .65), (1., lip))
            if lod == 1 and self.width > .18:
                profile = (*profile[:2], (.81, .31), profile[-1])
        elif self.width < .134:
            sides = 5
            profile = ((0., 1.), (neck, .59), (.84, .21), (1., lip))
        elif self.width < .172:
            sides = 6
            profile = ((0., 1.), (neck, .59), (neck+.08, .68), (.84, .21), (1., lip))
        else:
            # The root is cast into the stone. Concentrate the extra
            # courses at the raised lip and at the end of long pendants.
            profile = ((0., 1.), (neck, .55), (neck+.058, .65), (.821, .31), (1., lip))
            if self.drop > 1.8:
                sides = 8
                profile = (profile[0], (neck-.115, .78), *profile[1:-1],
                           (.929, .14 if broken else .19), profile[-1])
            elif self.drop < 1.2:
                sides = 6
        rings = []
        for t, r in profile:
            ring = []
            offset = self.width*(.21*sin(seed+4*t) + .09*cos(7*t))*sin(t*pi)
            for i in range(sides):
                a = tau*i/sides
                # The leading rib runs full length. A shorter one forks
                # at the shoulder and runs out before the last constriction.
                turn = a+seed+.47*sin(3*t+seed)
                ridge = max(0., cos(turn))**8
                split = max(0., cos(turn+1.23+.72*t))**7
                rib = .91+.16*cos(3*a+seed+1.5*t)+.25*ridge+.22*split*(1-t)
                rib -= .13*max(0., cos(turn-1.42))**4*sin(pi*t)
                u = self.width*r*rib*cos(a) + offset
                v = self.thickness*(r*rib*sin(a) + .2*sin(2.6*t))
                h = self.top-self.drop*t + min(self.width, .38*self.drop)*r*.23*sin(pi*t)*cos(a+seed)
                if broken and not lod and t == 1.:
                    h += min(.042*self.drop, .23*self.width)*(.5-.5*cos(a))*(.8+.2*sin(4*a+seed))
                ring.append(xyz(self.root + self.axis*complex(u, v), h))
            rings.append(ring)
        start = len(mesh.points)
        if broken and not lod:
            # Turn the lip inward and up, with an actual shadowed throat.
            rim = rings[-1]
            cx, _, cz = (sum(axis)/sides for axis in zip(*rim, strict=True))
            for f, lift in ((.63, .002), (.41, min(.043, .064*self.drop))):
                rings.append([(cx+(x-cx)*f, h+lift, cz+(z-cz)*f) for x, h, z in rim])
            profile = (*profile, (1., lip*.63), (1., lip*.41))
            # The recessed throat can share the last row of the bore.
            # Preserve the hard outer rim and the inner shadow on the lip.
            mesh.rings(rings, profile, seed, self.width, self.drop,
                       balance_faces=True, profile_uv=mesh.stone_uv(rings, seed, .56))
        elif not lod and sides == 3:
            straw(mesh, rings, seed)
        else:
            needle(mesh, rings, profile, seed, self.width, self.drop)
        if self.top < TOP:
            # At the thinnest hems a chipped root can protrude on both sides.
            for k in range(1, sides-1):
                mesh.indices.extend((start, start+k+1, start+k))


@dataclass(frozen=True)
class Mantle:
    centre: complex
    bottom: float
    scale: float
    seed: float
    drift: complex | None
    marking: int | None
    divisions = (40, 16, 12)
    stations = ((0, 1, 2, 3, 4, 6, 7, 9, 10, 11, 12, 13, 14, 15),
                (0, 2, 4, 6, 8, 10, 12, 15), (0, 3, 5, 7, 10, 15))

    def recess(self, a, y, corner, radius):
        if self.marking is not None and 2.37 < y < 4.:
            # The stock 28 cm square number is just 9 mm proud of the
            # concrete. Leave this panel in a sheltered hollow between
            # two projecting lips.
            if cos(a-self.marking*pi/2) > .81:
                return min(radius, .328/corner)
        return radius

    def profile(self, lod):
        profile = ((0., .82), (.027, .77), (.075, .61), (.15, .41),
                   (.23, .32), (.31, .23), (.46, .14), (.59, .11), (.75, .12),
                   (.84, .14), (.881, .224), (.916, .18), (.94, .29),
                   (.96, .26), (.982, .50), (1., .57))
        selected = tuple(profile[i] for i in self.stations[lod])
        if lod:
            return selected
        # A long wall of wet flowstone between head and foot. Preserve
        # the narrow courses where the mineral breaks away from the paint.
        return sorted((*selected, (.185, .388), (.279, .269), (.359, .216),
                       (.427, .151), (.515, .124), (.638, .121), (.714, .109),
                       (.783, .135)))

    def grow(self, mesh, lod):
        # Fused capital above a much narrower waist. The lower terraces
        # spread over the floor and are cut off by the sand on the banks.
        sides = self.divisions[lod]
        profile = self.profile(lod)
        height = TOP - self.bottom
        rings = []
        for t, breadth in profile:
            ring = []
            for i in range(sides):
                a = tau*i/sides
                p = self.seed
                # The outer folds are irregular, but the square section
                # breaks through the calcite where the flow runs thin.
                corner = max(abs(cos(a)), abs(sin(a)))
                ridge = .5 + .5*cos(8*a + 1.1*sin(3*a+p) + .57*sin(6*t+p))
                broad = .60 + .22*sin(3*a+p+1.6*t) + .14*cos(5*a+2*p)
                depth = self.scale*breadth*(broad + .44*ridge**2)
                # The water cuts deep channels between a few hanging
                # ribs. Only the wet side of the capital forms a shelf.
                angle = a+.22*sin(4*t+p)
                runnel = max(0., cos(5*angle+.7*sin(3*a+p)-p))**5
                rim = .268+.057*sin(2*a+p)+.035*cos(7*a+p)
                bank = max(0., 1.-abs(t-rim)/.089)**2
                ledge = .51+.24*sin(p+3*a)+.17*cos(p-5*a)
                cut = .081*(.6 + cos(2*a+p))*sin(pi*t)**2
                y = TOP - t*height + .025*sin(4*a+p)*sin(pi*t)
                crown = min(1., max(0., (y-2.67)*1.6))
                depth += self.scale*crown*(.088*bank*ledge-.064*runnel*sin(pi*t))
                if 1.1 < y < 2.71:
                    depth = min(.199, depth)
                radius = .319/corner + depth - cut
                radius = self.recess(a, y, corner, radius)
                if self.drift is not None and 2.42 < y < 4.52:
                    if abs(rect(radius, BEARING+a)-self.drift) < .81:
                        radius = min(radius, .335/corner)
                ring.append(xyz(self.centre + rect(radius, BEARING+a), y))
            # Keep the texture join on the back of the numbered face.
            turn = (self.marking or 0)*sides//4 + sides//2
            turn %= sides
            rings.append(ring[turn:]+ring[:turn])
        mesh.rings(rings, profile, self.seed, .53, height,
                   profile_uv=mesh.stone_uv(rings, self.seed))


class FlutePier(Mantle):
    """The leeward side of the western duct above the wet flute."""
    divisions = (44, 24, 16)

    def profile(self, lod):
        # Three successive waterlines under the lip of the duct.
        ledges = ((.183, .39), (.268, .22), (.50, .14), (.665, .128))
        if lod < 2:
            ledges += ((.209, .29), (.253, .31), (.294, .186), (.388, .17), (.56, .11))
        if not lod:
            ledges += ((.122, .435), (.157, .37), (.236, .33),
                       (.331, .193), (.434, .152), (.539, .12), (.699, .126))
        return sorted((*super().profile(lod), *ledges))

    def recess(self, a, y, corner, radius):
        # Leave a sheltered patch above the spring. The plate sits at
        # 2.788–3.372 m, behind the fluted rim of the artifact seat.
        u, v = cos(a), sin(a)
        brow = 3.66 + .09*sin(4*a+.18) + .056*cos(9*a)
        if 2.58 < y < brow and u > .69+.048*sin(6*y):
            return min(radius, .299/corner)
        # Paint survives along the drier face around the corner.
        lip = 1.14 + .17*sin(4*a+.6) + .074*cos(11*a)
        if lip < y < 2.91+.12*sin(5*a) and -v > .684+.033*cos(5*y):
            return min(radius, .304/corner)
        if y > 2.73:
            # Runoff gathered under the joint and left rounded bosses
            # which merge into the shoulder as the crust thickens.
            fold = 9*a + .7*sin(4*a+1.6*y) + .31*sin(6*y)
            spill = max(0., cos(fold))**2
            bead = .5+.5*cos(17*y+.56*sin(7*a)+.24*sin(19*a))
            bank = min(1., (y-2.73)*2.1, (TOP-y)*2.5)
            radius += bank*(.062*spill + .039*bead + .014*sin(17*a-y))
        return radius

    def fringe(self):
        # Embed every root in the thick capital. Only the short teeth
        # hang free below its lower folds.
        top = 4.54
        for u, v, width, tip in ((.53, -.436, .093, 3.38), (.472, -.497, .042, 3.54),
                                 (.618, -.26, .136, 3.51), (.58, -.113, .043, 3.69),
                                 (.565, .249, .077, 3.24), (.418, .495, .091, 3.44),
                                 (.14, .435, .104, 3.13), (-.36, .418, .143, 3.20),
                                 (-.5, .15, .061, 3.39), (-.541, -.305, .136, 3.01),
                                 (-.363, -.459, .073, 3.27), (-.247, -.502, .103, 3.42)):
            base = rect(1., BEARING)*complex(u, v)
            axis = -1j*base/abs(base)
            yield Pipe(self.centre+base, axis, width, width*.76, top-tip, 8*u+5*v, top)


class StripedCorner(Mantle):
    """The paired 17/18 plate above the black and yellow corner."""
    divisions = (40, 18, 14)
    stations = (*Mantle.stations[:2], (0, 3, 5, 7, 8, 10, 15))

    def recess(self, a, y, corner, radius):
        # Two faces seen obliquely from the ramp. The plate extends
        # from 2.750 to 3.411 m, with the old paint below 2.367 m.
        # Leave the lip below the stripes and taper the side returns
        # behind the chamfer, even at the sparsest ring subdivision.
        lip = 1.16 + .17*sin(5*a+.6) + .09*cos(9*a)
        brow = 3.94 + .12*cos(5*a) + .064*sin(8*a+.2)
        edge = .105 + .061*sin(3*y) + .036*sin(7*y)
        if lip < y < brow and cos(a+pi/4) > edge:
            return min(radius, .299/corner)
        return radius


class StorePier(StripedCorner):
    """The paint runs down almost to the wet asphalt beside the water cases."""

    def recess(self, a, y, corner, radius):
        lip = .94+.13*sin(3*a+.26)
        edge = .095+.044*cos(4*y)
        if lip < y < 4.05+.095*sin(5*a) and cos(a+pi/4) > edge:
            return min(radius, .299/corner)
        return radius


@dataclass(frozen=True)
class Exposure:
    """Part of an old painted face left above the last standing water."""
    bearing: float
    half_angle: float
    lintel: float
    upturn: float = 0.


# The lee of each pier dries first. Seen across the trolley the three
# adjacent paint breaks turn towards one another. The outer two still
# carry the hanging deposits above No. 27 and the choir.
PAINT = {
    5.749: Exposure(.91, .86, 3.13),
    8.769: Exposure(-.16, 1.18, 3.63),
    11.436: Exposure(-.98, .73, 2.92, upturn=.58),
    # Follow the same level into the stores, west turn and quiet ward.
    -12.970: Exposure(-1.28, .71, 2.73),
    -12.563: Exposure(.35, .89, 3.32),
    -9.352: Exposure(1.40, .65, 2.53),
}


@dataclass(frozen=True)
class LanePier(Mantle):
    paint: Exposure

    def profile(self, lod):
        # A horizontal arrest line crosses all six posts, independent
        # of how far the foot of the column has sunk into the asphalt.
        height = TOP-self.bottom
        band = ((1.04, .20), (1.107, .24), (1.161, .205), (1.23, .125))
        if lod:
            band = band[1::2]
        rows = [(t, w) for t, w in super().profile(lod) if not 1.01 < TOP-t*height < 1.31]
        return sorted(rows+[((TOP-y)/height, w) for y, w in band])

    def recess(self, a, y, corner, radius):
        radius = super().recess(a, y, corner, radius)
        p = self.paint
        rim = 1.15+.039*cos(6*a+self.seed)+.036*sin(11*a+.6*self.seed)
        # Leave the supporting fold behind the broken pocket at the choir.
        rim += p.upturn*max(0., cos(a))**6
        brow = p.lintel+.22*sin(4*a+self.seed)+.14*cos(8*a+.36*self.seed)
        edge = p.half_angle+.081*sin(5*y+a)+.064*cos(7*y+self.seed)
        if rim < y < brow and cos(a-p.bearing) > cos(edge):
            return min(radius, .299/corner)
        return radius


class WreckPier(Mantle):
    """Dry side of the post behind the abandoned car on the south road."""

    def recess(self, a, y, corner, radius):
        radius = super().recess(a, y, corner, radius)
        # A shell has come away from the face seen past the respirator
        # door. Keep the low footprint and the return carrying the flag.
        face = cos(a-2.95+.13*sin(3*y))
        toe = 1.02+.18*sin(5*a+.6)+.08*cos(9*a)
        shoulder = 3.40+.25*sin(3*a+.18)+.094*cos(7*a+.9)
        if toe < y < shoulder and face > .56+.08*cos(6*y+a):
            return min(radius, .299/corner)
        if y > 2.77:
            # Cut an oblique channel up into the capital. The shoulder
            # forks as it passes the two corners, then dies into the slab.
            furrow = .5+.5*cos(5*a+.69*sin(3*a)+1.85*(y-3.5))
            bank = min(1., (y-2.77)*2., max(0., .39+.73*face))
            dry = bank*(.24+.64*furrow**2)
            radius -= dry*max(0., radius-.326/corner)
        return radius


class BarrelPier(Mantle):
    """Leave a narrow vertical rib bearing the small luminous blisters."""
    # Keep both edges of the rib directly under the cluster at distance.
    divisions = (48, 18, 18)
    stations = ((0, 1, 2, 3, 4, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15),
                (0, 2, 4, 6, 7, 8, 10, 12, 15), (0, 3, 5, 7, 8, 10, 15))

    def recess(self, a, y, corner, radius):
        if 1.01+.19*sin(7*a) < y < 3.96+.12*cos(5*a) and cos(a+.07) > .679:
            if 1.4 < y < 2.37 and sin(a) > .25:
                # This channel carries the cold blisters next to the car.
                # Keep their seat, but chip through the outer edges of
                # the flow where they turn onto the exposed concrete.
                nick = max(0., sin(13*a+.74*sin(6*y)))**4
                edge = min(1., abs(y-1.663)*3.2)
                return (.392-.049*edge*nick)/corner
            return min(radius, .302/corner)
        return radius


def weathered_face(mesh, rows, seed, panel):
    """Unroll the pleats at a consistent stone scale, including the returns."""
    from make_pack import cross, difference, unit
    from wrecks import facet
    # The long panels used to share one UV tile with the smallest folds.
    # Measure across the shoulders as well as over the narrow waist.
    n, m = len(rows), len(rows[0])
    start = len(mesh.points)
    arc = [0.]
    for i in range(m):
        if i:
            arc.append(arc[-1]+sum(dist(row[i], row[i-1]) for row in rows)/n)
    for i in range(m):
        u = (arc[i]-.5*arc[-1])/.70+.17*sin(seed)
        for j, row in enumerate(rows):
            p = row[i]
            across = difference(row[min(i+1, m-1)], row[max(i-1, 0)])
            down = difference(rows[min(j+1, n-1)][i], rows[max(j-1, 0)][i])
            normal = unit(cross(across, down))
            # The crown folds tightly back on itself. Bias its shading
            # toward the wall normal so adjacent pleats cannot invert it.
            bias = .61*max(0., 1.-(TOP-p[1])*1.9)
            normal = unit((normal[0]-bias*panel.along.imag, normal[1],
                           normal[2]+bias*panel.along.real))
            tangent = unit(cross(down, normal))
            side = unit(cross(normal, tangent))
            mesh.vertex(p, normal, tangent, side, (u, (TOP-p[1]-.5*panel.depth)/.70))
            if i+1 < m and j+1 < n:
                a = start + i*n + j
                mesh.indices.extend((a, a+n, a+1, a+1, a+n, a+n+1))
    # The outline is recessed into concrete by at least 29 mm, and
    # its upper edge is in the slab. Only the lift's two recessed
    # returns cross openings in the underlying concrete.
    if not panel.crosses_opening:
        return
    # Fold all four boundaries back into the structure. Pair the upper and
    # lower edge samples directly, without drawing a fan across the hollows.
    def bury(p):
        u = ((complex(p[0], p[2])-panel.start)/panel.along).real
        return xyz(panel.start+panel.along*complex(u, -.108), p[1])

    a, b = [[bury(p) for p in row] for row in (rows[0], rows[-1])]
    for i in range(1, m-2):
        facet(mesh, (a[i], b[i], b[i+1], a[i+1]), .13, seed)
    for i in range(m-1):
        facet(mesh, (rows[0][i], a[i], a[i+1], rows[0][i+1]), .26, seed)
        facet(mesh, (rows[-1][i], rows[-1][i+1], b[i+1], b[i]), .39, seed)
    for i, j in ((0,1), (-1,-2)):
        edge = [row[i] for row in rows]
        for p, q in zip(edge, edge[1:]):
            quad = (p, q, bury(q), bury(p))
            tri = (bury(p), bury(q), a[j])
            facet(mesh, quad if i == 0 else quad[::-1], .58, seed)
            facet(mesh, tri if i == 0 else tri[::-1], .13, seed)
        foot = (b[i], b[j], a[j])
        facet(mesh, foot if i == 0 else foot[::-1], .13, seed)


@dataclass(frozen=True)
class Curtain:
    """A broken pleated face growing out of a planar section of the garage."""
    start: complex
    along: complex
    width: float
    seed: float
    depth: float
    bud: complex | None
    relief: tuple[float, float] | None
    crosses_opening: bool

    def grow(self, mesh, lod):
        spacing = .097 if self.crosses_opening or self.bud is not None else .116
        steps = max(7, ceil(self.width / (spacing, .18, .324)[lod]))
        profile = ((0., 1.), (.055, .96), (.16, .73), (.31, .59), (.40, .46),
                   (.54, .32), (.73, .18), (.89, .125), (.94, .14), (1., 0.))
        if lod:
            use = (0, 2, 3, 5, 6, 8, 9) if lod == 1 else (0, 3, 5, 6, 9)
            profile = tuple(profile[i] for i in use)
        elif not self.crosses_opening:
            profile = (profile[0], *profile[2:])
        rings = []
        # Right to left so the outward normal faces the aisle.
        for t, weight in profile:
            ring = []
            for i in range(steps+1):
                u = self.width*(1 - i/steps)
                phase = 2.4*u + self.seed + .91*sin(u*1.27-self.seed)
                wave = .5 + .5*cos(phase + .26*sin(2*phase))
                flute = .5 + .5*cos(u*18 + 1.2*sin(phase) + .53*sin(t*7))
                drop = self.depth*(.56 + .37*wave + .076*flute + .055*sin(6.7*u+phase))
                y = TOP - t*drop
                v = weight*(.36 + .33*wave + .40*flute**2)
                if y < 2.73:
                    v = min(v, .225)
                if self.bud is not None:
                    d = abs(complex(u, y) - self.bud)
                    v *= min(1., .035 + (d/.62)**2)
                if self.relief is not None:
                    centre, lintel = self.relief
                    if y < lintel:
                        v = min(v, .029 + max(0., abs(u-centre)-.59)**2)
                # The crumbling ends leave islands of the original concrete.
                # A cut follows the same bedding down the face, deepening
                # where a lip was torn off by the water.
                bevel = min(.43*self.width, .69+.13*sin(self.seed+6*t))
                turn = min(1., u/bevel, (self.width-u)/bevel)
                fault = max(0., cos(7*u+self.seed+.68*sin(t*5+u)))**7
                retreat = turn*(1-.39*fault-.065*cos(33*u+3*t))
                v = min(v, (v+.029)*retreat-.029)-.038*t**6
                ring.append(xyz(self.start+self.along*complex(u, v), y))
            rings.append(ring)
        weathered_face(mesh, rings, self.seed, self)
        if lod:
            return
        # A broken fringe hangs from the last fold. Follow the actual
        # stone edge rather than a second, independently sampled curve.
        rng = Random(self.seed)
        for i in range(1, steps, rng.randint(3, 5)):
            x, y, z = rings[-2][i]
            local = (complex(x, z)-self.start)/self.along
            if local.imag < .049 or y < 1.36:
                continue
            for side in (-1, 1):
                p = complex(x, z) + self.along*complex(.012*side, -.020)
                pipe = Pipe(p, self.along, rng.uniform(.013, .041), .021,
                            rng.uniform(.14, .49), rng.uniform(0., tau), y)
                pipe.grow(mesh, lod)


# Slab to floor spills. Along each host panel, the narrow channel heads
# for a measured deposit at the foot of the wall. The width is the
# half-span of the final terrace. Keep a break at the lift door.
FANS = {
    -7.983-10.228j: ((7.36, .86, .73),),
    -2.105-1.628j: ((.91, .73, .66),),
    -.406+2.707j: ((1.85, .79, .64),),
    -5.796+.520j: ((2.67, 1.36, .78),),
    -4.567+12.204j: ((4.86, 1.62, .92),),
    1.804-7.182j: ((3.91, .86, .73), (.92, .91, .85)),
    16.282-18.742j: ((5.52, 1.57, 1.06),),
    38.262-10.438j: ((15.60, 1.13, .86), (11.43, .97, .44)),
}


@dataclass(frozen=True)
class Cascade:
    head: complex
    along: complex
    width: float
    reach: float
    seed: float
    bud: complex | None

    def grow(self, mesh, lod):
        # A thin fluted sheet becomes a flight of two scalloped dams.
        # Only the lowest, nearly horizontal lamina runs past the stripe.
        courses = ((4.75, .47, .47), (3.4, .44, .35), (2.91, .36, .24),
                   (2.38, .32, .175), (1.45, .27, .146), (1.13, .38, .18),
                   (.98, .51, .255), (.92, .52, .22), (.81, .72, .26),
                   (.736, .88, .70), (.682, .96, .93), (.647, 1., 1.), (.514, .97, .98))
        use = (range(13), (0, 2, 4, 6, 8, 9, 11, 12), (0, 3, 5, 8, 10, 12))[lod]
        steps = (16, 12, 8)[lod]
        rings, profile = [], []
        for i in use:
            h, span, reach = courses[i]
            depth = self.reach*reach if h < .8 else reach
            ring = []
            for k in range(steps+1):
                t = 1 - 2*k/steps
                phase = 7*t+self.seed+.27*sin(5*h)
                u = self.width*span*(t + .14*sin(2*h+self.seed))
                v = depth*(.27+.66*(1-t*t)+.18*sin(phase)+.11*cos(3*phase))
                if .77 < h < 2.7:
                    v = min(v, .285)
                if self.bud is not None:
                    v *= min(1., (abs(complex(u, h)-self.bud)/.68)**2)
                p = self.head + self.along*complex(u, v)
                ring.append(xyz(p, h+.013*cos(phase)))
            for side in (-1, 1):
                p = self.head + self.along*complex(self.width*span*side, -.071)
                ring.append(xyz(p, h))
            rings.append(ring)
            profile.append(((TOP-h)/4.3, span))
        mesh.rings(rings, profile, self.seed, self.width, 4.3,
                   profile_uv=mesh.stone_uv(rings, self.seed))


# Thin calcite flags grow across a sloping fissure. The bands along the
# lip follow the last two broken waterlines of the same sheet. Width is
# signed so runoff can lead to either side without reversing the normals.
@dataclass(frozen=True)
class Flag:
    head: complex
    along: complex
    width: float
    drop: float
    seed: float

    def sample(self, u, t):
        fan = u if self.width > 0 else 1.-u
        roll = self.seed + 11*fan + .58*sin(5*t+self.seed)
        length = (.51 + .49*fan - .14*fan**14 + .058*sin(12*fan+self.seed)
                  + .033*cos(19*fan-.2))
        # A nick in one generation of stone persists as a subdued scar
        # in the next. The folds gather into a rough, fractured fringe.
        crack = max(0., cos(17*fan+2*self.seed))**8
        chip = .017*sin(39*fan+self.seed) + .059*crack
        # Unequally folded pleats. The stone thins out into two sharp,
        # skewed corners below the final corrugation.
        x = abs(self.width)*((u-.5)*(1.-.23*t) + .048*sin(8*t+self.seed))
        y = TOP - self.drop*t*(length-t**3*chip)
        v = (.161 + .064*sin(roll) + .029*cos(2*roll+.9) + .193*(1-t)**2
             + .021*sin(48*t+.8*sin(roll)) + .014*sin(3*roll+2*t))
        # Set the final ledge back to leave room for the exposed needles.
        v = min(v, .205 + max(0., .964-t)*.67)
        return self.head+self.along*complex(x, v), y

    def steps(self, lod):
        return (15, 7, 5)[lod] if abs(self.width) < 1. else (25, 12, 8)[lod]

    def trace(self, u, t, lod):
        # Project onto the real, piecewise linear edge of each mesh.
        # This keeps the thin inclusions attached at every distance.
        n = self.steps(lod)
        k = min(n-1, int(n*u))
        a, h = self.sample(k/n, t)
        b, j = self.sample((k+1)/n, t)
        return a + (b-a)*(n*u-k), h + (j-h)*(n*u-k)

    def grow(self, mesh, lod):
        # Keep every sample under the luminous scars. The upper leaf
        # dies into the pier and needs just a few broad folds there.
        levels = ((0., .227, .35, .57, .71, .763, .837, .919, .964, 1.),
                  (0., .45, .71, .837, .964, 1.), (0., .55, .964, 1.))[lod]
        n = self.steps(lod)
        rings = []
        for t in levels:
            front, back = [], []
            for i in range(n+1):
                u = i/n
                p, y = self.sample(u, t)
                thick = (.011 + .132*(1.-t)**1.4)*(.64+.36*sin(u*pi))
                front.append(xyz(p, y))
                back.append(xyz(p-self.along*thick*1j, y))
            rings.append(front[::-1]+back)
        mesh.rings(rings, [(t, 1.-t) for t in levels], self.seed, abs(self.width), self.drop,
                   profile_uv=mesh.stone_uv(rings, self.seed, .56))
        # A fan cap would bridge the hollows under the folded lip. Stitch
        # only the thickness of the stone at each sample along that edge.
        del mesh.indices[-6*n:]
        end = len(mesh.points)-2*n-3
        for i in range(n):
            a, b = end+i, end+2*n+1-i
            mesh.indices.extend((a, a+1, b, b, a+1, b-1))
        if self.drop > 2.45:
            for piece in fringe(self, lod, OPAQUE):
                piece.grow(mesh, lod)
        if lod == 0:
            rng = Random(self.seed)
            for i in range(1, n, 2):
                p, y = self.sample(i/n, 1.)
                width = rng.uniform(.009, .036)
                # Embed each root between the actual two final edge
                # vertices, including chips where the lip turns back up.
                a, h = self.sample(i/n, .964)
                root = p+.13*(a-p)-.003j*self.along
                Pipe(root, self.along, width, .016,
                     rng.uniform(.03, .17), i+self.seed, y+.13*(h-y)).grow(mesh, lod)


@dataclass(frozen=True)
class Band:
    flag: Flag

    def grow(self, mesh, lod):
        # Light only escapes from thin, chipped places in successive
        # growth layers. Offset the fractures so the two ends of a
        # blade disappear into stone at different rates.
        flag = self.flag
        rng = Random(flag.seed)
        left, right = rng.uniform(.13, .31), rng.uniform(.64, .86)
        scars = ((.964, left, .119, .021), (.964, right, .072, .029),
                 (.837, right-.047, .086, .011), (.919, left+.093, .045, .008))
        for level, centre, span, gauge in scars[:(4, 3, 2)[lod]]:
            n = (5, 4, 2)[lod]
            rings = []
            for i in range(n+1):
                f = i/n
                u = centre + (2*f-1)*span
                p, y = flag.trace(u, level, lod)
                ridge = sin(pi*f)**.74
                grain = sin(11*f+flag.seed+73*level)
                radius = gauge*(.024 + ridge*(.78+.38*grain))
                depth = -.006 + .012*ridge + .003*grain
                ring = [xyz(p+flag.along*complex(0, depth+v), y+h)
                        for v, h in ((.003, .26*radius*grain), (0., -radius),
                                     (-.012, 0.), (0., radius))]
                rings.append(ring)
            mesh.rings(rings, [(i/n, 1.) for i in range(n+1)], flag.seed,
                       gauge, abs(flag.width)*span*2, wrap=centre)


@dataclass(frozen=True)
class Spar:
    root: complex
    level: float
    reach: complex
    drop: float
    radius: float
    seed: float

    def grow(self, mesh, lod):
        if self.radius < (0., .014, .029)[lod]:
            return
        sides = 4 if not lod and self.radius > .014 else 3
        rings = []
        profile = ((0., .76), (.76, 1.), (1., .037))
        for t, r in profile:
            ring = []
            for k in range(sides):
                v = rect(self.radius*r, self.seed+tau*k/sides)
                ray = self.root + self.reach*t + v
                ring.append(xyz(ray, self.level-self.drop*t))
            rings.append(ring)
        needle(mesh, rings, profile, self.seed, self.radius, self.drop)


# Side of the square support, offset along the face, signed width, drop,
# and the seed for the pleating. Opposing currents cut through the west
# post and the north elbow. The two leaves on 35 frame the yellow number.
FLAGS = {
    -21.762: ((2, -.018, -.78, 3.13, 1.72), (1, .09, .64, 2.67, .42)),
    -19.078: ((3, .037, .73, 2.21, 2.45),),
    -18.659: ((0, .34, .41, 2.57, 2.3), (3, -.06, -.69, 2.16, 5.26)),
    -12.563: ((0, .13, .57, 2.86, 2.79),),
    -9.352: ((1, -.02, .92, 3.02, .57),),
    -3.244: ((1, .09, -.61, 2.44, 4.23),),
    -3.973: ((3, -.05, -.89, 2.54, 4.48), (0, -.08, -.67, 2.11, 3.26)),
    5.334: ((3, .16, .76, 1.48, 1.34),),
    11.436: ((2, .02, .88, 2.81, 5.76),),
    5.749: ((2, -.13, -.64, 2.69, .28),),
    11.857: ((1, .08, .73, 2.98, 3.21), (2, -.15, -.57, 1.96, 2.63)),
    17.548: ((2, .048, -.91, 2.85, .96),),
}

# The broader sheets run down the retaining walls above the heads of
# the evacuees. Stay clear of the two sloping entrances and the lift.
SHAWLS = {
    -7.983-10.228j: ((6.59, 2.54, 3.09, 2.7),),
    -5.796+.520j: ((3.69, -2.37, 2.96, 3.47), (5.17, 1.39, 2.12, 4.41)),
    -4.567+12.204j: ((4.11, 2.24, 2.21, 1.19),),
    1.804-7.182j: ((2.67, -2.88, 2.73, 5.14),),
    -.235-13.008j: ((1.38, -1.68, 2.14, 4.69),),
    38.262-10.438j: ((13.78, 2.27, 2.66, 2.37),),
}


def flags(name, origin):
    if name in PANELS:
        for wall in SEAMS[PANELS[name]]:
            for u, width, drop, seed in SHAWLS.get(wall.start, ()):
                head = wall.start-origin + wall.along*complex(u, .018)
                yield Flag(head, wall.along, width, drop, seed)
    else:
        for post in COLONIES[name.removeprefix('organ_')]:
            centre = complex(post.x, post.z)-origin
            for face, u, width, drop, seed in FLAGS.get(post.x, ()):
                along = rect(1., BEARING+(face-1)*pi/2)
                head = centre + along*complex(u, .337)
                yield Flag(head, along, width, drop, seed)


# A few fine needles have translucent cores. Leave the thicker spars
# opaque so their silhouettes stay legible in the backlight.
LUMINOUS = (0, 3, 5, 12, 16, 20)
OPAQUE = tuple(i for i in range(22) if i not in LUMINOUS)


def fringe(flag, lod, needles):
    rng = Random(flag.seed)
    for i in range(22):
        f = i/21
        u = (.77 if flag.width > 0 else .23) + (f-.5)*.082
        root, level = flag.trace(u, .964, lod)
        v = (f-.5)*min(.274, .35*abs(flag.width))
        reach = flag.along*complex(v+rng.uniform(-.019, .019), rng.uniform(.023, .059))
        drop = rng.uniform(.084, .23)*(.56+.64*sin(pi*f))
        r = .032 if i in (6, 13) else rng.uniform(.006, .023)
        seed = rng.random()*tau
        if i in needles:
            yield Spar(root, level, reach, drop, r, seed)
            if flag.drop > 2.9 and i in (0, 3, 5, 17):
                length = .27 + .16*cos(4*f+flag.seed)**2
                yield Pipe(root, flag.along, .006, .004, length, i, level)


@dataclass(frozen=True)
class Frost:
    flag: Flag

    def grow(self, mesh, lod):
        # A fan of aragonite crystals. Bind the needles directly to
        # the last waterline at each LOD, even where it curls inwards.
        for piece in fringe(self.flag, lod, LUMINOUS):
            piece.grow(mesh, lod)


def inclusions(name, x, z):
    if name == escarpment.GROUP:
        yield escarpment.Amber(escarpment.Wall(escarpment.HOST.start-complex(x, z)))
    for flag in flags(name, complex(x, z)):
        yield Band(flag)
        if flag.drop > 2.45:
            yield Frost(flag)


def post_shapes(post, origin):
    rng = Random(f'capital:{post.x}')
    centre = complex(post.x, post.z) - origin
    height = TOP - post.bottom
    scale = min(1.09, .66 + 3.2*post.width)
    if post.x == -15.653:
        pier = FlutePier(centre, post.bottom-.096, scale, rng.uniform(0., tau), None, None)
        yield pier
        yield from pier.fringe()
        return
    drift = next((p-centre-origin for p, _ in BROWS if abs(p-centre-origin) < .95), None)
    marking = {-18.659: 0, -3.244: 0, 8.171: 0, 5.749: 1, 17.548: 0,
               5.334: 3, 14.884: 0}.get(post.x)
    mantle = {17.548: StripedCorner, 5.334: StorePier, 14.884: BarrelPier,
              -3.244: WreckPier}.get(post.x, Mantle)
    paint = PAINT.get(post.x)
    base = (centre, post.bottom-(.096 if post.exposed else .178), scale,
            rng.uniform(0., tau), drift, marking)
    yield LanePier(*base, paint) if paint else mantle(*base)
    # Unequal clutches on opposite sides. The inner row runs close to
    # the shaft while the outer lip hangs free high above the player.
    for row in range(3):
        bearing = BEARING + post.face*pi/2 + row*2.19 + rng.uniform(-.31, .31)
        count = rng.randint(4, 6)
        for i in range(count):
            f = (i+.5)/count
            a = bearing + (f-.5)*rng.uniform(1.24, 1.94)
            axis = rect(1., a-pi/2)
            width = rng.uniform(.097, .226)
            radius = rng.uniform(.39, .475) if row == 1 else rng.uniform(.52, .81)
            peak = 2.96 if row == 1 else 1.93
            drop = min(height*.95, peak*(.31+.69*sin(pi*f))*rng.uniform(.72, 1.05))
            if marking is not None:
                # Shorter blades over the numbered face, so the plate is
                # legible from the aisle and only the ends overlap its rim.
                turn = a - BEARING - marking*pi/2
                if cos(turn) > .6 and abs(radius*sin(turn)) < .16 + width*.35:
                    drop = min(drop, 1.39)
                if mantle is StripedCorner and sin(turn) < -.48:
                    drop = min(drop, 1.62+.31*cos(5*turn+.31))
                if mantle is StorePier and sin(turn) > .52:
                    drop = min(drop, 1.99+.39*sin(4*turn))
                if mantle is WreckPier and drop < 1.55:
                    # Preserve the long teeth at the sides of the break,
                    # with a few narrow tips in the middle.
                    pocket = max(0., cos(turn-2.95))
                    drop *= 1.-pocket**5*(.53+.24*sin(9*turn))
                    width *= 1.-.41*pocket**3
            if paint:
                # The hanging skin tears high above the exposed side.
                # Keep the original tongues falling down the return.
                turn = a-BEARING-paint.bearing
                gap = max(0., cos(turn))**4
                drop *= 1.-gap*(.57+.21*sin(11*turn+row))
                width *= 1.-.5*gap
            yield Pipe(centre + 1j*axis*radius, axis, width, width*rng.uniform(.52, 1.04),
                       drop, rng.uniform(0., tau))
            if i % 2:
                root = centre + axis*complex(.092, radius+.118)
                yield Pipe(root, axis, rng.uniform(.018, .046), .029, drop*.79, rng.uniform(0., tau))
    # Fine, nearly straight soda straws from fractures beyond the capital.
    # One short, ragged fringe catches the light on the side facing the aisle.
    a = BEARING + post.face*pi/2 + rng.uniform(-.63, .63)
    for i in range(rng.randint(9, 15)):
        axis = rect(1., a + .061*i - pi/2)
        root = centre + 1j*axis*rng.uniform(.72, 1.04)
        yield Pipe(root, axis, rng.uniform(.013, .043), .021,
                   rng.uniform(.32, min(1.82, height)), rng.uniform(0., tau))
    if mantle is StripedCorner:
        # A scalloped hood and two longer straws against the return.
        # Their roots are cast into the slab just above the capital.
        axis = rect(1., BEARING-pi/2)
        for u, v, width, drop in ((-.295, .36, .088, 1.94), (-.235, .412, .036, 1.65),
                                  (-.134, .426, .069, 1.10), (-.061, .404, .022, 1.227),
                                  (.082, .373, .102, .97), (.145, .453, .029, 1.18),
                                  (.227, .386, .053, 1.38), (.302, .433, .019, 1.47)):
            yield Pipe(centre+axis*complex(u, v), axis, width, width*.76,
                       drop, rng.uniform(0., tau))


@dataclass(frozen=True)
class Outcrop:
    """A broken rib running across a joint under the pitched eastern slab."""
    origin: complex
    across: complex
    # Distance along the fracture, lateral drift, width to one side, drop.
    course: tuple
    seed: float

    def grow(self, mesh, lod):
        from wrecks import facet
        sections = []
        # The slab climbs from 4.743 m to 4.762 m along this crack.
        # Cast each course into its underside, below its upper surface.
        for run, shift, width, drop in self.course:
            phase = self.seed+run*13
            cut = .12*sin(phase)
            profile = ((-.87, 0.), (-1., .32), (-.58+cut, .69), (-.31, .76-cut),
                       (.03+cut, 1.), (.61, .65+cut), (.72+cut, .39), (1., .21), (.71, 0.))
            section = []
            for i in (range(9), (0,1,2,4,5,7,8), (0,1,4,7,8))[lod]:
                u, t = profile[i]
                p = self.origin+self.across*complex(shift+u*width, run)
                section.append(xyz(p, 4.766-drop*t))
            sections.append(section)
        if lod:
            # From the street keep every break in the outline, sharing
            # normals between neighbouring facets until the player is near.
            run = self.course[-1][0]-self.course[0][0]
            profile = [((u-self.course[0][0])/run, w) for u, _, w, _ in self.course]
            mesh.rings(sections, profile, self.seed, .19, run)
            del mesh.indices[-3*(len(sections[0])-2):]
        else:
            for a, b in zip(sections, sections[1:]):
                # The closing edge is entirely within the slab at 4.766.
                for i in range(1, len(a)):
                    p = a[i]
                    facet(mesh, (a[i-1], p, b[i]), self.seed+.21*i, .17)
                    facet(mesh, (a[i-1], b[i], b[i-1]), self.seed+.21*i, .17)
        for rim in (sections[0][::-1], sections[-1]):
            hub = tuple(sum(axis)/len(rim) for axis in zip(*rim))
            for i, p in enumerate(rim):
                facet(mesh, (hub, rim[i-1], p), self.seed, .39)


def east_joint(root, along):
    # The longer splinters carry the drag of the curtain back across the
    # reveal. Shorter transverse breaks die in exposed concrete overhead.
    yield Outcrop(root, along, (
        (-.054,-.24,.12,.17), (.03,-.31,.38,.38), (.21,-.18,.37,.53),
        (.39,-.09,.29,.45), (.46,-.13,.21,.6), (.51,-.14,.20,.64),
        (.63,-.032,.22,.46), (.686,-.019,.19,.52), (.76,.098,.19,.547),
        (.812,.074,.168,.34), (.87,.043,.15,.23),
        (1.11,.16,.12,.14), (1.27,.13,.04,.05)), 1.15)
    yield Outcrop(root, along, (
        (-.03,.12,.06,.10), (.10,.067,.16,.35), (.18,.086,.16,.31),
        (.25,.023,.13,.46), (.33,.084,.093,.24), (.52,.26,.075,.17),
        (.70,.28,.036,.048)), 2.31)
    yield Outcrop(root, along, (
        (.30,-.47,.082,.23), (.53,-.42,.19,.47), (.71,-.36,.19,.56),
        (.86,-.38,.13,.68), (.93,-.33,.16,.46), (1.11,-.39,.12,.53),
        (1.21,-.41,.14,.27), (1.38,-.31,.035,.08)), 3.95)
    yield Outcrop(root, -1j*along, (
        (-.25,-.12,.06,.21), (.04,-.31,.16,.24), (.22,-.40,.17,.27),
        (.42,-.49,.18,.16), (.53,-.48,.126,.26), (.8,-.52,.069,.085),
        (.94,-.57,.08,.14), (1.16,-.70,.022,.039)), 5.52)
    yield Outcrop(root, -1j*along, (
        (-.12,-.84,.12,.19), (.18,-.79,.16,.35), (.29,-.88,.18,.22),
        (.46,-.96,.122,.27), (.57,-1.06,.105,.15), (.84,-1.16,.061,.092),
        (.99,-1.19,.06,.05), (1.08,-1.28,.051,.131), (1.3,-1.34,.04,.046)), .74)
    yield Outcrop(root, -1j*along, (
        (.24,-.15,.048,.083), (.49,-.14,.083,.15), (.59,-.20,.06,.072),
        (.78,-.32,.033,.039)), .97)
    yield Outcrop(root, along, (
        (.18,-.035,.056,.28), (.218,-.044,.117,.47), (.27,.052,.082,.55),
        (.35,.063,.078,.31), (.44,.09,.062,.36), (.48,.13,.033,.12)), 4.93)


def wall_shapes(wall, origin):
    if wall == escarpment.HOST:
        yield escarpment.Wall(wall.start-origin)
        # Retain the old cascade at the striped kerb where the new
        # broken waterline and the amber pocket empty onto the deck.
        for u, width, reach in FANS[wall.start]:
            yield Cascade(wall.start-origin+wall.along*u, wall.along, width, reach, 2.67, wall.bud-u)
        return
    rng = Random(f'drape:{wall.start}')
    # The long retaining panels continue under the outdoor streets.
    # Stop at the inboard edge of the opening in the slab.
    lo = max(.01, min(p.real for p in wall.stem)-2.95)
    hi = min(abs(wall.end-wall.start)-.01, max(p.real for p in wall.stem)+2.95)
    if wall.start.real > 19. and wall.start.imag < -9.:
        # Hand off to the gate at the break in the ramp ceiling.
        lo, hi = ((.08, 6.74) if wall.along.real > 0 else (11.26, hi))
    length = hi-lo
    start = wall.start - origin + wall.along*lo
    bud = wall.bud-lo if wall.bud is not None else None
    depth = min(3.92, 1.72 + wall.radius*12.)
    if length < 1.3:
        depth = min(2.53, depth)
    relief = None
    # Keep a slim film in the recess at the free-for-all start and along
    # the steep ramp. The broad scallops stay above the two openings.
    for point, lintel in ((-6.94-5.84j, 3.2), (-24.61+16.73j, 4.53)):
        local = (point-wall.start)/wall.along
        if 0 < local.real < abs(wall.end-wall.start) and 0 < local.imag < .6:
            relief = (local.real-lo, lintel)
    crosses_opening = wall.start in (-7.983-10.228j, -2.105-1.628j)
    yield Curtain(start, wall.along, length, rng.uniform(0., tau), depth, bud, relief, crosses_opening)
    # Closely spaced, deep, knife-edged vanes gather in scalloped banks.
    phase = rng.uniform(0., tau)
    count = ceil(length/.295)
    for i in range(count):
        u = length*(i+rng.uniform(.29, .71))/count
        swell = .5 + .5*sin(2.75*u + phase)
        width = rng.uniform(.152, .329)*(.74+.47*swell)
        drop = rng.uniform(.84, 1.31) + swell*rng.uniform(.51, 1.47)
        if length < 1.3:
            drop = min(drop, 1.57)
        if bud is not None and abs(u-bud.real)<.33:
            drop = min(drop, TOP-bud.imag-.22)
        offset = .038 if drop > 1.98 else rng.uniform(.12, .43)
        root = start + wall.along*complex(u, offset)
        yield Pipe(root, wall.along, width, width*.76, drop, rng.uniform(0., tau))
        lip = root + wall.along*complex(.088, rng.uniform(.32, .58))
        height = rng.uniform(.36, 1.25) + .53*swell
        if i % 2:
            yield Pipe(lip, wall.along, rng.uniform(.047, .159), .088, height, rng.uniform(0., tau))
        for _ in range(rng.randrange(3)):
            straw = lip + wall.along*complex(rng.uniform(-.15, .15), rng.uniform(.02, .22))
            yield Pipe(straw, wall.along, rng.uniform(.013, .043), .023,
                       rng.uniform(.35, 1.64), rng.uniform(0., tau))
    if bud is not None:
        # A pair of longer tongues frames the wet, glowing core, with
        # shorter straws breaking off just above the opening.
        for offset, width, extra in ((-.17, .18, .64), (.12, .148, .28),
                                     (.045, .081, -.13), (-.044, .073, -.17)):
            root = start + wall.along*complex(bud.real+offset, .017)
            yield Pipe(root, wall.along, width, width*.64, TOP-bud.imag+extra, rng.uniform(0., tau))
    if wall.start == 19.199-11.553j:
        yield from east_joint(start+wall.along*length, wall.along)
    for u, width, reach in FANS.get(wall.start, ()):
        head = wall.start-origin + wall.along*u
        recess = wall.bud-u if wall.bud is not None else None
        yield Cascade(head, wall.along, width, reach, rng.uniform(0., tau), recess)


def groups():
    for name, posts in COLONIES.items():
        origin = sum(complex(p.x, p.z) for p in posts) / len(posts)
        shapes = [over_bank(s, origin) for p in posts for s in post_shapes(p, origin)]
        shapes.extend(flags('organ_'+name, origin))
        yield 'organ_' + name, origin.real, origin.imag, shapes
    for name, key in PANELS.items():
        walls = SEAMS[key]
        origin = sum(w.start + w.along*w.stem[2].real for w in walls) / len(walls)
        shapes = [over_bank(s, origin) for w in walls for s in wall_shapes(w, origin)]
        shapes.extend(flags(name, origin))
        yield name, origin.real, origin.imag, shapes


def grow(surface, shape, lod):
    shape.grow(surface, lod)


def check_position(group, x, y, z):
    """Keep broad overhangs above head height and narrow in the aisles."""
    assert .30 < y < 4.77
    p = complex(group.x+x, group.z+z)
    if group.name in PANELS:
        if group.name == escarpment.GROUP:
            # The concrete is continuous uphill of the end of the stripe.
            # Keep the new shoulder close to that face over the steep sand.
            bank = escarpment.HOST
            u = (p-bank.start)/bank.along
            if -2.84 < u.real <= -.42 and -.09 < u.imag < .42 and 2.26 < y < 4.77:
                return
        for wall in SEAMS[PANELS[group.name]]:
            local = (p-wall.start) / wall.along
            limit = .31 if .77 < y < 2.70 else 1.47
            if (-.42 < local.real < abs(wall.end-wall.start)+.42 and
                    -.37 < local.imag < limit):
                return
    else:
        for post in COLONIES[group.name.removeprefix('organ_')]:
            local = (p-complex(post.x, post.z))/rect(1., BEARING)
            limit = .66 if 1.1 < y < 2.70 else 1.62
            if max(abs(local.real), abs(local.imag)) < limit:
                return
    raise AssertionError((group.name, p, y))
