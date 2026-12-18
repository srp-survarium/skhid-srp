"""Soft luminous tissue protected by the dry flutes of the anomaly.

The same pendant defines both the visible light source and the bounce on
the surrounding concrete. A few nearly spent nodules grow up at each
search site. The three deepest curtains carry split, hooked outer ribs.
"""
from dataclasses import dataclass
from cmath import rect
from itertools import islice
from math import atan2, cos, hypot, pi, sin, tau
from random import Random

from garage import DUCT, ROOT, SLAB, world
from spectrum import deposit


@dataclass(frozen=True)
class Lobe:
    root: tuple[float, float, float]
    length: float
    radius: float
    bearing: float
    seed: float

    def grow(self, surface, lod):
        # The skin pinches into a stalk, swelling below a girdle of
        # mineral ribs. Unequal pleats wind around the axis as it tapers.
        sides = (17, 11, 6)[lod] if self.radius > .067 else (9, 6, 4)[lod]
        if not lod and self.radius < .041:
            sides = 6
        profile = [(0., .23), (.17, .38), (.41, .70), (.56, .96), (.68, 1.),
                   (.77, .92), (.86, .73), (.95, .34), (1., .054)]
        if lod or self.radius < .054:
            profile = profile[::2] if lod != 2 else [profile[0], profile[3], profile[6], profile[-1]]
        # Thin beads keep their two ends and widest rib at every distance.
        if lod and self.radius < (0., .025, .04)[lod]:
            sides -= 1
        if lod == 1 and self.radius < .045:
            del profile[3]
        rings = []
        ox, oy, oz = self.root
        ca, sa = cos(self.bearing), sin(self.bearing)
        for t, r in profile:
            ring = []
            for i in range(sides):
                a = tau*i/sides*(1 if self.length > 0 else -1)
                rib = 1 + .23*cos(5*a + self.seed + t*1.6) + .1*cos(3*a - self.seed)
                # A constriction on one side breaks the smooth bulb outline.
                rib *= 1 + .28*sin(11*t + self.seed + .84*cos(a))*sin(3.14*t)
                u = self.radius*(r*rib*cos(a) + .31*sin(4*t+self.seed)*t)
                v = self.radius*r*rib*.68*sin(a)
                ring.append((ox + ca*u - sa*v, oy - self.length*t, oz + sa*u + ca*v))
            rings.append(ring)
        # Keep the seam periodic at the bulb, but taper the vascular
        # grain near constrictions so the centre stays visible through
        # the wet, almost transparent ends.
        mapped = [[(self.seed/tau+(i/sides-.5)*(.19+.81*r), .025+.95*t)
                   for i in range(sides+1)] for t, r in profile]
        up = -1 if self.length > 0 else 1
        if not lod and self.radius < .067:
            surface.spire(rings, profile, self.seed, self.radius, self.length, up, mapped)
        else:
            surface.rings(rings, profile, self.seed, self.radius, self.length, profile_uv=mapped,
                          tip_normal=up)


@dataclass(frozen=True)
class Spar:
    root: tuple[float, float, float]
    length: float
    radius: float
    bearing: float
    seed: float
    lean: complex

    def grow(self, mesh, lod):
        # A rhomb with narrow bevels. On each face a different thickness
        # of hydrated calcite remains below the fracture. The facets meet
        # along real edges; the light travelling down them shares one UV.
        if self.radius < (0., .045, .081)[lod]:
            return
        edges = ((1., .07), (.88, .29), (.06, .71), (-.34, .64),
                 (-1., -.05), (-.88, -.34), (.04, -.71), (.38, -.61))
        if lod == 2:
            edges = edges[::2]
        rings = ((0., .73), (.367, .91), (.484, .98), (.573, .89),
                 (.612, .93), (.719, .83), (.848, .48), (.96, .143), (1., .041))
        if lod == 1:
            rings = tuple(rings[i] for i in (0, 2, 5, 6, 8))
        elif lod == 2:
            rings = tuple(rings[i] for i in (0, 4, 5, 8))
        elif self.radius < .066:
            # Keep the bevels, the high shoulder and the plane of the break.
            rings = tuple(rings[i] for i in (0, 2, 4, 5, 6, 7, 8))
        else:
            rings = (*rings[:6], (.775, .734), (.797, .747), *rings[6:8],
                     (.974, .152), (.991, .071), rings[-1])
        ox, oy, oz = self.root
        origin = complex(ox, oz)
        axis = rect(self.radius, self.bearing)
        rows = []
        for t, r in rings:
            rim = []
            slip = axis*(.152+.056*cos(self.seed))*sin(t*pi)
            centre = origin + t*self.lean + slip
            for u, v in edges:
                # Tilt the termination and index the lower terraces
                # obliquely. The last ring lands on the drip emitter.
                skew = (.078*u*cos(self.seed)+.126*v*sin(self.seed))*sin(pi*t)
                p = centre + axis*complex(u, v)*r
                rim.append((p.real, oy-(t+skew)*self.length, p.imag))
            rows.append(rim)
        count = len(edges)
        # Follow facet widths instead of spending as many texels on
        # a narrow bevel as on the broad face next to it.
        arc = [0.]
        for i, p in enumerate(edges):
            u, v = edges[(i+1) % count]
            arc.append(arc[-1]+hypot(p[0]-u, p[1]-v))
        for i in range(count):
            j = (i+1) % count
            for k, rim in enumerate(rows):
                across = unit(delta(rim[j], rim[i]))
                for b, a in enumerate((i, j)):
                    down = delta(rows[min(k+1, len(rows)-1)][a], rows[max(0, k-1)][a])
                    normal = unit(cross(across, down))
                    t, r = rings[k]
                    uv = self.seed/tau + (arc[i+b]/arc[-1]-.5)*(.26+.74*r), .121+.782*t
                    mesh.vertex(rim[a], normal, across, cross(normal, across), uv)
                if k:
                    p = len(mesh.points)-4
                    mesh.indices.extend((p, p+1, p+2, p+2, p+1, p+3))
        # Close the end grain with a downward normal. Every root extends
        # above the slab; only this tiny wet edge can be seen from below.
        start = len(mesh.points)
        for p in rows[-1]:
            mesh.vertex(p, (0., -1., 0.), (1., 0., 0.), (0., 0., 1.), (.5, .89))
        for i in range(1, count-1):
            mesh.indices.extend((start, start+i, start+i+1))


def delta(a, b):
    return tuple(i-j for i, j in zip(a, b, strict=True))


def unit(v):
    scale = hypot(*v)
    return tuple(c/scale for c in v)


def cross(a, b):
    x, y, z = a
    u, v, w = b
    return y*w-z*v, z*u-x*w, x*v-y*u


def minerals(heart, seed, angle, rng):
    # Keep the original three optical centres and the water drop paths.
    # A fork at the western bend, overlapping twins above the crossing,
    # and a comb of finer, longer crystals in the cleft by the pillar.
    breadth, sprays = {
        'elbow': (.78, ((.21, 4, .58), (3.17, 3, .46))),
        'crossing': (.89, ((.85, 3, .56), (2.92, 3, .48), (5.16, 3, .39))),
        'pillar': (.55, ((1.38, 6, .59), (4.72, 5, .73))),
    }[heart.name]
    r = heart.radius*breadth
    centre = rect(.31*r*sin(4+seed), angle)
    yield Spar((0., heart.height, 0.), heart.length, r, angle, seed, centre)
    for a, count, size in sprays:
        for i in range(count):
            t = (i+rng.uniform(.09, .81))/count
            direction = angle+a+1.24*(t-.5)
            root = rect(r*rng.uniform(.59, .93), direction)
            fall = (.91-.34*abs(t-.46))*rng.uniform(.86, 1.052)
            width = size*r*(.51+.43*sin(t*pi))*rng.uniform(.72, 1.1)
            lean = root*complex(rng.uniform(.01, .36), rng.uniform(-.19, .27))
            yield Spar((root.real, heart.height, root.imag), fall*heart.length, width,
                       direction+.43, rng.random()*tau, lean)


@dataclass(frozen=True)
class Pendant:
    name: str
    x: float
    z: float
    height: float
    length: float
    radius: float

    def lobes(self):
        rng = Random('lobes/' + self.name)
        bearing = rng.random()*tau
        if self.name in ('elbow', 'crossing', 'pillar'):
            yield from minerals(self, rng.random()*tau, bearing, rng)
            return
        yield Lobe((0., self.height, 0.), self.length, self.radius*.49, bearing, rng.random()*tau)
        for i in range(rng.choice((1, 2))):
            a = bearing + 2.4*i + rng.uniform(-.3, .3)
            d = self.radius*rng.uniform(.73, 1.08)
            root = (d*cos(a), self.height, d*sin(a))
            yield Lobe(root, self.length*rng.uniform(.51, .96), self.radius*rng.uniform(.18, .41),
                       a + .6, rng.random()*tau)

    def tip(self, index=0):
        """World contact for the water thread at the centre of this terminal face."""
        lobe = next(islice(self.lobes(), index, None))
        x, y, z = lobe.root
        offset = (lobe.lean if isinstance(lobe, Spar) else
                  rect(.31*lobe.radius*sin(4 + lobe.seed), lobe.bearing))
        return self.x+x+offset.real, y-lobe.length, self.z+z+offset.imag

    def reflection(self, template):
        # The three hard zones reflect all the way down into their pools.
        # At the ward the unshadowed fill must die above the bed. The
        # broken light reaching the sleeper comes through the teeth.
        reach = {'wgate': (4.72, 1.32), 'rib': (4.01, 1.33), 'north': (4.18, 1.27),
                 'road': (2.70, 1.16), 'roost': (3.09, 1.24), 'egate': (5.50, 1.37)}
        radius, intensity = ((4.24, 1.57) if self.radius > .3 else
                             reach.get(self.name, (3.78, 1.30 + .10*sin(self.x))))
        name = 'weeping_' + self.name
        x, y, z = self.tip()
        color = 0xffd2ba77 - 2**32 if self.name == 'wgate' else deposit(self.name).bounce
        return dict(template, name=name, full_name=ROOT + name,
                    position=(x, y - .13, z),
                    color=color, intensity=1 + .87*(intensity-1), radius=radius,
                    affect_specular=True)


def throat(bay):
    return Pendant(bay.name, bay.x, bay.z, 4.75,
                   *{'crossing': (1.79, .434), 'pillar': (1.61, .326), 'elbow': (1.79, .372)}[bay.name])


def satellite(name, x, z):
    # Long, brighter drops at the thresholds and in the central clefts.
    # The smaller secondary branches remain nearly dormant.
    rng = Random('satellite/' + name)
    return Pendant(name, x, z, 4.75, rng.uniform(.72, 1.05), rng.uniform(.122, .241))


def grow(surface, g, lod):
    """From the broad, fluted waterline to a pinched, mineralised straw."""
    if g.length < 0:
        surface.grow(g, lod)
        return
    if g.radius < (0., .06, .135)[lod]:
        return
    broad = g.radius > .145
    sides = (14, 9, 6)[lod] if broad else (7, 5, 4)[lod]
    if g.radius > .375:
        sides = (24, 14, 9)[lod]
    elif not lod and g.radius < .06:
        sides = 5
    # The first loops run into the host. A recessed band behind a torn
    # lower lip casts a short shadow even on the dry side of the duct.
    profile = ((0., .89), (.16, .97), (.29, .878), (.39, .746),
               (.46, .768), (.547, .598), (.67, .485), (.73, .43),
               (.831, .238), (.904, .165), (.982, .081), (1., .023))
    if g.length > 2.45*g.radius:
        profile = ((0., .924), (.105, 1.), (.193, .812), (.281, .662),
                   (.336, .694), (.48, .479), (.64, .307), (.69, .273),
                   (.83, .154), (.95, .103), (.98, .112), (1., .022))
    if not lod and broad:
        # A few broken mouths show the exposed core. Fracture the
        # collar on an oblique plane, preserving the original anchors.
        t, w = profile[-2]
        end = w*(.45+.32*cos(g.seed))
        profile = (*profile[:-1], (.5+.5*t, w*.87), (1., end))
        if g.radius < .255:
            profile = tuple(profile[i] for i in (0, 1, 3, 4, 6, 8, 9, 10, 11, 12))
    elif lod == 1:
        stages = ((0, 2, 7, 11) if g.radius < .105 else
                  (0, 2, 4, 7, 11) if g.radius < .22 else (0, 2, 4, 7, 10, 11))
        profile = tuple(profile[i] for i in stages)
    elif lod == 2 or g.radius < .06:
        profile = tuple(profile[i] for i in (0, 2, 6, 11))
    else:
        profile = tuple(profile[i] for i in (0, 1, 3, 4, 6, 8, 11))
    x, h, z = g.root
    rim = rect(g.radius, g.bearing)
    seed = g.seed
    # Leave deep scallops along the lip but let them die away before
    # the bend of a fine straw. A furrow cannot travel across its axis.
    depth = g.radius/(g.radius + 3*hypot(*g.bend) + 1.5*hypot(*g.reach))
    loops = []
    for t, r in profile:
        ring = []
        centre = complex(x, z)+complex(*g.bend)*(4*t*(1-t))+complex(*g.reach)*t
        for i in range(sides):
            a = tau*i/sides
            flute = .148*cos(4*a+seed+.45*t)+.079*sin(7*a-seed)+.063*cos(3*a+5*t)
            if broad:
                lip = max(0., cos(8*a+seed+1.6*t))**4
                flute += .086*lip*sin(pi*t)-.067*cos(2*a-3*t+seed)
            slip = .119*sin(3*a+seed)+.076*cos(a-seed*2)
            drop = t + depth*slip*sin(t*pi)*(1-t)
            p = centre + rim*complex(cos(a), sin(a)*(g.aspect+(1-g.aspect)*t))*r*(1+flute)
            ring.append((p.real, h-drop*g.length, p.imag))
        loops.append(ring)
    layout = surface.stone_uv(loops, seed, .70 if broad else .56)
    if not lod and not broad:
        surface.spire(loops, profile, seed, g.radius, g.length, -1, layout)
    else:
        surface.rings(loops, profile, seed, g.radius, g.length, tip_normal=-1, profile_uv=layout)


def carapace(heart, growth):
    # Relative duct coordinates. The elbow and crossing both meet steel
    # at 4.12 m on one side of the leak, bare concrete at 4.73 on the other.
    # The wide folded casing bridges the change of level before it splits.
    rng = Random('casing/' + heart.name)
    ledges = {
        'elbow': ((-.06, .193, DUCT, .52, .792, .61, .13),
                  (.013, -.323, SLAB, 1.08, .736, .66, -.05),
                  (.543, .531, DUCT, .461, .62, .478, .93),
                  (.835, .994, DUCT, .375, .531, .622, 1.39)),
        'crossing': ((-.12, .42, DUCT, .55, .879, .57, -.17),
                     (-.117, -.307, SLAB, 1.17, .908, .665, .01),
                     (.496, .236, DUCT, .438, .51, .543, .76)),
        'pillar': ((-.341, .06, SLAB, .97, .838, .572, 1.48),
                   (.107, .087, SLAB, .858, .809, .59, .073),
                   (.214, -.386, SLAB, .714, .573, .481, 1.16)),
    }
    for u, v, y, depth, width, aspect, azimuth in ledges[heart.name]:
        x, z = world(u, v)
        yield growth((x, y+.038, z), depth, width, aspect, azimuth-.356, rng.random()*tau,
                     reach=(-.24*x, -.24*z))
    # Narrow flanges bear down the sides, leaving the inside of the
    # split exposed. Several end as close pairs where the casing chipped.
    for i in range(11):
        a = tau*(i + rng.uniform(-.24, .24))/11
        direction = rect(1., a)
        p = heart.radius*direction*rng.uniform(.97, 1.25)
        end = p*complex(rng.uniform(-.36, .053), rng.uniform(-.16, .21))
        bend = p*complex(rng.uniform(.075, .25), rng.uniform(-.18, .16))
        length = heart.length*rng.uniform(.565, .94)
        yield growth((p.real, heart.height, p.imag), length,
                     heart.radius*rng.uniform(.295, .614), .57, a+1.57, rng.random()*tau,
                     (bend.real, bend.imag), (end.real, end.imag))


@dataclass(frozen=True)
class WallBud:
    name: str
    point: tuple[float, float, float]
    normal: tuple[float, float]
    radius: float

    def lobes(self, origin_x, origin_z):
        # Flatten the narrow axis against the host. A smaller blister
        # follows each side of the main sac, set into the wall itself.
        x, y, z = self.point
        nx, nz = self.normal
        rng = Random(self.name)
        for offset, level, r in ((0., 1., 1.), (-1.23, .42, .48), (.91, 1.26, .61)):
            d = offset*self.radius
            root = (x - origin_x - nz*d, y + level*self.radius, z - origin_z + nx*d)
            yield Lobe(root, r*self.radius*2.7, r*self.radius, atan2(nx, -nz), rng.random()*tau)

    def reflection(self, template):
        x, y, z = self.point
        nx, nz = self.normal
        # The two door blisters throw soft light onto the crouched
        # figures. The lower one on the wreck picks up the ribcage.
        radius, intensity = {
            'seam_south_bud_0': (3.31, 1.19),
            'seam_south_bud_1': (2.89, 1.15),
            'veins_east_bud_0': (3.98, 1.27),
        }.get(self.name, (2.38, 1.24))
        color = 0xffbdb479 if self.name.startswith(('seam_passage_', 'seam_south_')) else 0xffaeb898
        return dict(template, name=self.name, full_name=ROOT + self.name,
                    position=(x+.37*nx, y, z+.37*nz), color=color - 2**32,
                    intensity=1 + .87*(intensity-1), radius=radius, affect_specular=True)


def crown(bay, growth):
    """Gravity reverses at the heart. Scales curve up around the dripping point.

    The folds sit inside the 1.05 m hard zone. Leave the water thread open,
    break the rim in the direction of the nearest access lane and let the
    broad plates under the spines disappear into the asphalt.
    """
    rng = Random('basin/' + bay.name)
    offset, count, peak = {'elbow': (.41, 5, .286), 'pillar': (-2.03, 4, .344),
                           'crossing': (2.18, 7, .405)}[bay.name]
    floor = .586 if bay.name == 'elbow' else bay.floor
    for i in range(count):
        a = offset + (i + rng.uniform(-.26, .26))*(tau-.73)/count
        w = rng.uniform(.26, .55)
        lift = peak*(.61 + .39*cos(2*a + offset))
        for j in range(-4, 5):
            phi = a + .093*j
            radial = complex(cos(phi), sin(phi))
            pos = radial*(w + .045*sin(j*1.72 + a) + .043*abs(j))
            length = .076 + lift*(1-abs(j)*.19)*rng.uniform(.55, 1.)
            drift = radial*complex(-.21, .08)*length
            bend = radial*complex(.26, rng.uniform(-.12, .02))*length
            p = (pos.real, floor-.028, pos.imag)
            yield growth(p, -length, rng.uniform(.061, .113), .52, phi,
                         rng.random()*tau, (bend.real, bend.imag), (drift.real, drift.imag))
            if j%2 == 0:
                pos += radial*.096
                yield growth((pos.real, floor-.039, pos.imag), -rng.uniform(.084, .156),
                             rng.uniform(.145, .212), .74, phi+.6, rng.random()*tau)
        for _ in range(10):
            phi = a + rng.uniform(-.35, .29)
            r = rng.uniform(w+.13, .88)
            yield growth((r*cos(phi), floor-.022, r*sin(phi)), -rng.uniform(.035, .106),
                         rng.uniform(.022, .078), .57, phi, rng.random()*tau)


def tassels(heart, growth):
    """Several uneven clusters of tapering tips, separated by open gaps."""
    rng = Random('verge/' + heart.name)
    for angle, count in ((.26, 6), (1.39, 3), (2.67, 8), (4.25, 4), (5.51, 3)):
        a = angle+rng.uniform(-.19, .23)
        b = rect(1., a)
        length = rng.uniform(.711, .944)*heart.length
        rim = b*heart.radius*rng.uniform(1.05, 1.327)
        for j in range(count):
            t = (j+rng.random())/count
            p = rim + b*complex(.038*cos(7*t), (t-.5)*.043*count)
            end = b*complex(-.084*t, .053*cos(j))
            depth = length*(.687+.28*sin(pi*t))*rng.uniform(.91, 1.1)
            yield growth((p.real, heart.height, p.imag), depth, rng.uniform(.051, .114),
                         .727, a, rng.random()*tau, reach=(end.real, end.imag))


@dataclass(frozen=True)
class Fissure:
    name: str
    x: float
    y: float
    z: float

    def threads(self, ox, oz):
        rng = Random('seep/' + self.name)
        for i in range(19):
            u = (i-9)*.088 + rng.uniform(-.041, .041)
            x, z = world(u, .046*sin(8*u) + rng.uniform(-.05, .05))
            weight = 1 - abs(u)
            root = (self.x+x-ox, self.y+.022, self.z+z-oz)
            yield Lobe(root, rng.uniform(.17, .36)*(.65 + .57*weight),
                       rng.uniform(.013, .048), -.356, rng.random()*tau)

    def reflections(self, template):
        # The long exposed fault in the east catches the underside of
        # the slab along its full length. Light each end of the fringe.
        ends = ((0., 0xffadbfd4, 2.03),)
        if self.name == 'egate':
            ends = ((-.63, 0xffabbccc, 1.57), (.58, 0xffc7d2d7, 1.69))
        elif self.name == 'center':
            ends = ((0., 0xffb8b69b, 1.51),)
        for index, (u, color, intensity) in enumerate(ends):
            dx, dz = world(u, 0.)
            name = f'rift_{self.name}_{index}'
            yield dict(template, name=name, full_name=ROOT + name,
                       position=(self.x+dx, self.y-.43, self.z+dz),
                       color=color-2**32, intensity=intensity,
                       radius=1.73 if self.name == 'center' else 2.04, affect_specular=True)
