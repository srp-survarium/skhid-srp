"""The water depot. Flowstone has sealed the abandoned cases and catch pans."""
from cmath import rect
from dataclasses import dataclass
from math import cos, pi, sin, tau
from random import Random


@dataclass(frozen=True)
class Lid:
    # Measured centre of the recessed top, bearing of the long slats
    # and rise per metre along and across them, in both London ports.
    centre: complex
    height: float
    angle: float
    slope: complex = 0j

    def at(self, q):
        return (self.centre + q*rect(1., self.angle),
                self.height + (q*self.slope.conjugate()).real)


WEST = Lid(-12.369-2.367j, 3.041, 1.470)
NORTH = Lid(-12.008+13.062j, 3.004, -1.445)
NORTH_BASE = Lid(-11.916+13.074j, 1.798, -1.544)
RADIO = Lid(-14.077+11.088j, 1.798, .308, .0004+.0003j)
BACK = Lid(6.011+6.087j, 3.025, 1.197, .0042+.0018j)
CROSS = Lid(7.886-3.868j, 3.006, 1.112, .0007+.0002j)
CROSS_BASE = Lid(7.459-4.732j, 1.796, 1.112, .0007+.0002j)
PAN = Lid(8.870-2.781j, 1.798, .662, -.0003-.0002j)
SOUTH = Lid(7.154-11.989j, 3.018, -.508, -.0026+.0035j)
SOUTH_BASE = Lid(7.154-11.983j, 1.801, -.357, -.0019+.0043j)
EAST = Lid(22.559-11.979j, 2.930, -.311, -.0015+.0041j)
STORE = Lid(21.507-11.587j, 1.714, -.389, -.0015+.004j)
JUGS = Lid(23.706-12.342j, 1.712, -.311, -.0015+.0041j)
GATE = Lid(25.996-8.335j, 3.089, .449, .0023+.0035j)
END = Lid(24.896-8.101j, 1.838, 1.368, .0042+.0014j)
BARRIER = Lid(26.685-8.027j, 1.860, -.255, -.0015+.0042j)

# Handle pivot on each lid and the yaw relative to the slats.
PANS = {PAN: (.39-.13j, .2), JUGS: (.57+.12j, .27)}
CANISTER = -.65+.175j

# Offset of the pour along the lid, side of the spill, width and fall.
STACKS = {
    'cargo_west': ((WEST, .31, -1, 1.24, .81), (NORTH, -.43, -1, .95, .73),
                   (RADIO, -.09, -1, .73, .37), (NORTH_BASE, -.41, -1, .71, .59)),
    'cargo_crossing': ((BACK, -.17, 1, 1.46, 1.03), (CROSS, .26, 1, .82, .68),
                       (PAN, .42, -1, .68, .47), (SOUTH, -.31, 1, 1.15, .81)),
    'cargo_gate': ((EAST, -.28, 1, 1.2, .92), (STORE, -.56, 1, .59, .34),
                   (JUGS, .59, 1, .6, .31), (GATE, -.05, -1, 1.57, .81),
                   (END, .49, 1, .84, .51)),
}


def visuals():
    # The lower cases were a work surface. Pans sit under the drips, the
    # cans still in reach from behind cover. Heights include model pivots.
    props = (
        (NORTH, .42-.26j, 'woter_tank', .021, .04),
        (RADIO, -.22-.21j, 'can', .002, .33),
        (PAN, PANS[PAN][0], 'frying_pan', .007, PANS[PAN][1]),
        (PAN, .75-.23j, 'pitcher_01', -.008, -.66),
        (CROSS_BASE, CANISTER, 'woter_tank', .021, 1.31),
        (STORE, -.68+.13j, 'woter_tank', .021, 1.41),
        (STORE, -.41+.16j, 'woter_tank', .021, 1.52),
        (JUGS, PANS[JUGS][0], 'frying_pan', .007, PANS[JUGS][1]),
        (BARRIER, .79-.06j, 'can', .002, -.64),
        (END, .79+.28j, 'can', .002, -.33),
    )
    for lid, q, prop, offset, yaw in props:
        p, h = lid.at(q)
        name = 'props/kitchen/' + prop
        yield dict(lib_name=name, visual_name=name, position=(p.real, h+offset, p.imag),
                   rotation=(0., lid.angle+yaw, 0.), scale=(1., 1., 1.))


@dataclass(frozen=True)
class Pour:
    edge: complex
    tangent: complex
    height: float
    width: float
    drop: float
    seed: float
    overhang: float = 1.

    def grow(self, mesh, lod):
        # A continuous flange flattens over the raised timber rim and
        # spills into short, thick folds down the face of the case.
        profile = ((0., -.32, -.021), (.14, -.24, .071), (.26, -.082, .128),
                   (.38, .047, .092), (.48, .094, .01), (.66, .072, -.39),
                   (.84, .036, -.78), (1., -.022, -1.))
        use = (range(8), (0, 2, 3, 5, 6, 7), (0, 2, 4, 7))[lod]
        profile = [profile[i] for i in use]
        steps = (16 if self.width < .95 else 19, 12, 7)[lod]
        rings = []
        for t, reach, level in profile:
            ring = []
            for i in range(steps+1):
                u = i/steps
                phase = tau*u + self.seed
                ridge = .5+.5*cos(6*phase+.61*sin(3*phase))
                weight = (.2+.8*sin(pi*u)**.54)*(.63+.23*ridge+.19*sin(3*phase))
                y = self.height + (level*weight*self.drop if t > .48 else level*(.68+.46*weight))
                v = reach*(.67+.55*weight) + .038*ridge*sin(t*pi)
                if v > 0.:
                    v *= self.overhang
                p = self.edge + self.tangent*complex(self.width*(.5-u), v)
                ring.append((p.real, y, p.imag))
            for side, h in ((-.5, ring[-1][1]), (.5, ring[0][1])):
                p = self.edge + self.tangent*complex(side*self.width, -.38+.27*t)
                ring.append((p.real, min(h-.02, self.height-.046), p.imag))
            rings.append(ring)
        mesh.rings(rings, profile, self.seed, self.width, self.drop,
                   wrap=self.seed % 1., crosswise=self.width < .95)


@dataclass(frozen=True)
class Accretion:
    point: complex
    height: float
    radius: float
    fall: float
    seed: float

    def grow(self, mesh, lod):
        if self.radius < (0., .073, .147)[lod]:
            return
        profile = ((0., 1.), (.29, .92), (.68, .61), (1., .112))
        if self.fall < 0:
            profile = ((0., 1.), (.44, .93), (.77, .77), (1., .57))
        if lod or self.radius < .041:
            profile = (profile[0], profile[2], profile[3])
        sides = (6, 5, 4)[lod] if self.radius > .07 else 4
        rings = []
        for t, r in profile:
            ring = []
            for i in range(sides):
                a = tau*i/sides
                radius = self.radius*r*(1+.21*sin(3*a+self.seed)+.16*cos(4*a+t))
                p = self.point + rect(radius, a if self.fall > 0 else -a)
                ring.append((p.real, self.height-self.fall*t, p.imag))
            rings.append(ring)
        if not lod and self.fall > 0 and self.radius < .041:
            mesh.spire(rings, profile, self.seed, self.radius, self.fall, -1,
                       mesh.stone_uv(rings, self.seed, .56))
        else:
            mesh.rings(rings, profile, self.seed, self.radius, self.fall)


def basin(lid, origin):
    q, yaw = PANS[lid]
    p, y = lid.at(q)
    return p-origin + .114j*rect(1., lid.angle+yaw), y


@dataclass(frozen=True)
class Waterline:
    centre: complex
    floor: float

    def grow(self, mesh, lod):
        # A mineral meniscus inside the bowl, 3 cm below the rim.
        # A dark centre survives where the catch pan finally ran dry.
        profile = ((0., .087, .004), (.41, .106, .029),
                   (.63, .118, .031), (1., .128, .002))
        rings = []
        sides = (21, 14, 8)[lod]
        for _, radius, level in profile:
            ring = []
            for i in range(sides):
                a = tau*i/sides
                p = self.centre + rect(radius+.006*sin(4*a), a)
                ring.append((p.real, self.floor+level*(.83+.24*cos(3*a)), p.imag))
            rings.append(ring)
        mesh.rings(rings, profile, 2.98, .118, .042)


def inclusions(name, x, z):
    for lid, *_ in STACKS[name]:
        if lid in PANS:
            yield Waterline(*basin(lid, complex(x, z)))
    if name == 'cargo_crossing':
        # A trace of the same mineral in the water collectors below
        # the two wells. Keep it confined to breaks in the thick skin.
        for lid in (PAN, CROSS_BASE):
            flow = runnel(lid, complex(x, z))
            for u, t, radius in ((.04, .18, .017), (-.12, .43, .013), (-.04, .45, .008)):
                p, h = flow.at(u, t)
                yield Accretion(p-.006j*flow.along, h, radius, radius*2.7, flow.seed)


# The cases below the two wells are staggered. The catch pan and
# canister sit on opposite shelves made by the two projecting lids.
# Anchor each run to the recessed boards. Sink the lip of the pan
# shelf deeper into the wood at the narrow turn beside the well.
# Each entry gives the local point, outward normal, width, fall and
# sideways travel along the brace.
RUNOFF = {
    CROSS: (1.044+.21j, 1., .49, .72, .11),
    PAN: (.52+.502j, 1j, .68, .87, -.28),
    CROSS_BASE: (-1.044+.29j, -1., .48, 1.02, -.22),
    SOUTH: (-.66-.526j, -1j, .69, 1., -.26),
    SOUTH_BASE: (-.55-.526j, -1j, .37, .82, .33),
}


@dataclass(frozen=True)
class Runnel:
    edge: complex
    along: complex
    height: float
    width: float
    fall: float
    sweep: float
    seed: float

    def at(self, u, t):
        # The flow backs up against a slat before draining sideways.
        # Narrow ridges persist across the exposed face, then sink
        # below the grain of the wood between the cross-braces.
        wave = self.seed + 8*u + .32*sin(7*t)
        flute = (.5+.5*cos(3*wave))**2
        lip = .31*sin(pi*t)**.4 + .69*(1-t)
        offset = self.sweep*t*t + .026*sin(self.seed+9*t)
        offset += self.width*.5*u*(.14+.86*lip)
        reach = (.067+.031*flute+.012*cos(wave))*(1-.82*abs(u)**3)
        reach *= 1-t**6
        p = self.edge + self.along*complex(offset, reach)
        y = self.height - self.fall*t*(.83+.09*flute+.066*cos(wave))
        return p, y

    def grow(self, mesh, lod):
        ts = ((0., .09, .18, .32, .43, .58, .77, 1.),
              (0., .18, .43, .7, 1.), (0., .32, .65, 1.))[lod]
        n = (18, 12, 6)[lod]
        rings = []
        for t in ts:
            ring = []
            for i in range(n+1):
                p, h = self.at(1-2*i/n, t)
                ring.append((p.real, h, p.imag))
            for x, h, z in (ring[-1], ring[0]):
                u = ((complex(x, z)-self.edge)/self.along).real
                p = self.edge+self.along*complex(u, -.018)
                ring.append((p.real, h, p.imag))
            rings.append(ring)
        mesh.rings(rings, [(t, 1-t) for t in ts], self.seed, self.width, self.fall)


def runnel(lid, origin):
    q, normal, width, fall, sweep = RUNOFF[lid]
    point, h = lid.at(q)
    along = -1j*normal*rect(1., lid.angle)
    return Runnel(point-origin, along, h, width, fall, sweep, h+lid.angle)


def well_cases(origin):
    for lid in RUNOFF:
        flow = runnel(lid, origin)
        yield flow
        # Wet shoulders turn over the front edge of the lid.
        edge = flow.edge+.056j*flow.along
        yield Pour(edge, flow.along, flow.height, flow.width, flow.fall*.57, flow.seed, .34)
        if lid in (CROSS_BASE, PAN):
            # Fine straight drips break away where the main flow
            # turns onto the diagonal. Roots sit on the near mesh.
            for i, t, radius, length in ((2, .18, .017, .26), (3, .32, .011, .12),
                                         (5, .43, .021, .24), (15, .32, .013, .21)):
                p, y = flow.at(1-i/9, t)
                yield Accretion(p-.006j*flow.along, y, radius, length, flow.seed+i)
    # A crust of lime seals the bottom of the last water canister.
    p, h = CROSS_BASE.at(CANISTER)
    rng = Random('collector')
    for i in range(12):
        point = p-origin + rect(rng.uniform(.115, .169), .3+i*.42)
        yield Accretion(point, h-.012, rng.uniform(.033, .079),
                        -rng.uniform(.034, .078), rng.random()*tau)


# At the cross-braced ends a thinner run of water has spilled over the
# very edge of the lid. Across the middle leave the timber readable.
ENDS = {
    RADIO: (-1, -.13, .52, .48),
    CROSS: (-1, .16, .69, .79),
    SOUTH: (-1, -.22, .58, .67),
    EAST: (1, .06, .78, .93),
    JUGS: (1, .28, .39, .31),
}


def crust(origin, lid, centre, side, width, drop):
    rng = Random(str(lid.centre))
    edge, h = lid.at(complex(centre, .585*side))
    tangent = rect(side, lid.angle)
    yield Pour(edge-origin, tangent, h, width, drop, rng.random()*tau)
    for i in range(14):
        u = (i+rng.random())/14
        q = edge-origin + tangent*complex(width*(u-.5), rng.uniform(.002, .042))
        length = drop*rng.uniform(.25, 1.1)*(.51+.49*sin(pi*u))
        yield Accretion(q, h+.043, rng.uniform(.015, .068), length, rng.random()*tau)
    # Successive deposits over the inner edge of the standing puddle.
    for i in range(13):
        u = centre+width*rng.uniform(-.43, .43)
        p, y = lid.at(complex(u, side*rng.uniform(.20, .43)))
        r = rng.uniform(.048, .17)
        yield Accretion(p-origin, y-.014, r, -r*rng.uniform(.54, 1.12), rng.random()*tau)
    if lid in (WEST, NORTH, CROSS, BACK, GATE):
        # A broken lip curls over the far slat on stacks approached
        # from both directions. Keep a gap above the operator's seat.
        p, y = lid.at(complex(-centre, -.585*side))
        yield Pour(p-origin, -tangent, y, width*.69, drop*.73, rng.random()*tau)
    if lid in ENDS:
        sign, v, span, fall = ENDS[lid]
        p, y = lid.at(complex(1.102*sign, v))
        along = rect(1., lid.angle-pi/2*sign)
        yield Pour(p-origin, along, y, span, fall, rng.random()*tau, .33)
        for i in range(9):
            u = span*(i-4)/11
            point = p-origin + along*complex(u, .012)
            radius = rng.uniform(.013, .031)
            yield Accretion(point, y+.03, radius, fall*rng.uniform(.17, .87), rng.random()*tau)
    if lid in PANS:
        # The pan's centre is 114 mm from the handle pivot. A shallow,
        # broken ring records the last water line inside the metal bowl.
        centre, y = basin(lid, origin)
        yaw = PANS[lid][1]
        for i in range(12):
            point = centre + rect(rng.uniform(.09, .125), yaw+.39*i)
            yield Accretion(point, y+.006, rng.uniform(.023, .044),
                            -rng.uniform(.018, .046), rng.random()*tau)


def groups():
    for name, cases in STACKS.items():
        origin = sum(item[0].centre for item in cases)/len(cases)
        shapes = [s for item in cases for s in crust(origin, *item)]
        if name == 'cargo_crossing':
            shapes.extend(well_cases(origin))
        yield name, origin.real, origin.imag, shapes


def grow(surface, shape, lod):
    shape.grow(surface, lod)


def check_position(group, x, y, z):
    p = complex(x+group.x, z+group.z)
    lids = [item[0] for item in STACKS[group.name]]
    if group.name == 'cargo_crossing':
        lids.extend((CROSS_BASE, SOUTH_BASE))
    for lid in lids:
        local = (p-lid.centre)/rect(1., lid.angle)
        if abs(local.real)<1.17 and abs(local.imag)<.78 and lid.height-1.11 < y < lid.height+.25:
            return
    raise AssertionError((group.name, p, y))


def check_project(render_visuals):
    from survivors import check_props
    check_props(render_visuals, visuals())
