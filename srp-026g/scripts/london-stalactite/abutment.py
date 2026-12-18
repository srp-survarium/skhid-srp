"""Calcite spalled from the feet of the piers, and one dry high-water line."""
from cmath import rect
from dataclasses import dataclass
from math import cos, dist, radians, sin


# Horizontal coordinates relative to the chamfer centres and the end of
# the south stripe. The stone in front of no. 35 meets three sloping sand
# triangles. Elsewhere the deck changes by less than 1 cm over a shell.
def bed(name, p):
    if name == 'bank':
        return min(1.75143 - .21733*p.real - .40119*p.imag,
                   1.79681 - .25094*p.real - .22214*p.imag,
                   1.80790 - .26290*p.real - .20718*p.imag)
    return {'flute': .585, 'choir': .580, 'cross': .578, 'stripe': .610}[name]


# Along the stripe, +i points out into the room.
WALL = (-3.359+1.197j) / abs(-3.359+1.197j)


@dataclass(frozen=True)
class Shell:
    name: str
    heel: float
    # Angle about the pier (metres along the stripe for the straight wall),
    # outer reach and height. Both ends of the fracture pass under the floor.
    trace: tuple[tuple[float, float, float], ...]

    def section(self, at, reach, height, lod):
        # A scalloped second lip just above the break. The earlier, broader
        # deposit extends under it, emerging again as a thin wash of stone.
        if self.name == 'stripe':
            origin, out = WALL*at, WALL*1j
            phase = at*14
        else:
            origin, out = 0j, rect(1., radians(at))
            phase = .21*at
        fold = .68 + .092*cos(phase) - .069*sin(phase*1.73)
        span = reach-self.heel
        # Bury the top edge inside the host and send the last edge below
        # the painted deck. At the two ends even the tallest rib disappears.
        top = max(0., height)
        sill = min(0., height)
        relief = .51 + .16*sin(phase*.68) + .09*cos(2.6*phase)
        ridge = min(.053, top*relief)
        # Some stretches feather out at deck level. The higher, shaded
        # inner edge survives where the thin apron has flaked away.
        erosion = (.5 + .5*cos(phase*1.45))**3
        toe = .195*ridge - erosion*.010
        # A scallop in the older rim catches a second film of lime. It
        # breaks into isolated steps above the water-worn outer edge.
        pocket = (.5+.5*sin(phase*.97+.56*cos(phase*1.83)))**3
        lip = fold + (.93-fold)*(.56+.17*sin(phase*.57))
        undercut = .006 + .013*(1.-.75*erosion)
        profile = ((0., .83*top), (.29, top), (fold-.067, ridge+.085*top),
                   (fold, ridge), (fold-undercut, .53*ridge),
                   (lip-.028, (.33-.12*erosion)*ridge),
                   (lip, (.38+.24*pocket)*ridge),
                   (lip+.013, (.32-.16*pocket)*ridge),
                   (1., toe), (1.048, -.034))
        for j in (range(10), (0, 1, 3, 4, 6, 8, 9), (0, 1, 4, 9))[lod]:
            u, h = profile[j]
            d = self.heel + span*u
            p = origin + out*d
            yield p.real, bed(self.name, p) + sill + h, p.imag

    def rows(self, lod):
        divisions = (4, 2, 1)[lod]
        for i, (a, b) in enumerate(zip(self.trace, self.trace[1:])):
            prev = self.trace[max(0, i-1)]
            after = self.trace[min(len(self.trace)-1, i+2)]
            for k in range(divisions):
                t = k/divisions
                # Keep authored notches but round their shoulders between breaks.
                angle = a[0] + (b[0]-a[0])*t
                width, rise = (a[j] + (b[j]-a[j])*t*t*(3-2*t)
                               + .42*t*(1-t)*((b[j]-prev[j])*(1-t) - (after[j]-a[j])*t)
                               for j in (1, 2))
                phase = angle*31 if self.name == 'stripe' else .48*angle
                chip = 4*t*(1-t)*sin(phase)
                yield list(self.section(angle, width+.018*chip, rise*(1+.09*chip), lod))
        yield list(self.section(*self.trace[-1], lod))


def grow(mesh, shell, lod):
    from make_pack import cross, difference, unit
    rows = list(shell.rows(lod))
    n, m = len(rows), len(rows[0])
    start = len(mesh.points)
    # Unroll the shelf about its stepped rim. Using the crumbling outer
    # toe to measure every band stretches the inner face at tight bends.
    tile = .56 if shell.name in ('stripe', 'bank') else .70
    rim = (3, 2, 2)[lod]
    arc = [0.]
    for a, b in zip(rows, rows[1:]):
        arc.append(arc[-1]+dist(a[rim], b[rim]))
    phase = shell.trace[0][0]*.173
    for i, row in enumerate(rows):
        u = .5 + .31*sin(phase) + (arc[i]-.5*arc[-1])/tile
        # Centre the radial coordinate on the same physical ledge, even
        # where the apron has been washed away down to the concrete.
        v = .5 + .29*cos(phase) - sum(dist(row[j], row[j+1]) for j in range(rim))/tile
        for j, p in enumerate(row):
            if j:
                v += dist(p, row[j-1])/tile
            along = unit(difference(rows[min(i+1, n-1)][j], rows[max(i-1, 0)][j]))
            down = difference(row[min(j+1, m-1)], row[max(j-1, 0)])
            normal = unit(cross(along, down))
            side = unit(cross(normal, along))
            mesh.vertex(p, normal, along, side, (u, v))
            if i+1 < n and j+1 < m:
                a = start + i*m + j
                mesh.indices.extend((a, a+m, a+1, a+1, a+m, a+m+1))


def groups():
    # Leave the pool against the right foot of the flute exposed.
    yield 'abutment_flute', -15.653, 5.842, [
        Shell('flute', .30, (
            (-91, .54, -.017), (-78, .81, .078), (-68, .99, .14),
            (-56, .91, .109), (-47, .96, .163), (-39, .87, .101),
            (-27, .88, .082), (-19, .81, -.018)))]
    # At the choir the last two flutes stop just over a yellow line.
    # A single broken shelf catches both and leaves the line readable.
    yield 'abutment_choir', 11.436, 2.245, [
        Shell('choir', .28, (
            (-81, .57, -.022), (-71, .86, .024), (-60, .98, .112),
            (-49, .95, .16), (-42, .98, .141), (-34, .878, .125),
            (-29, .76, .073), (-23, .72, .038), (-15, .781, .095),
            (-4, .94, .126), (3, .885, .133), (14, .81, .063),
            (20, .84, .018), (29, .72, -.016)))]
    # The crate hides most of the east side of no. 27.
    yield 'abutment_cross', 5.749, -11.403, [
        Shell('cross', .30, (
            (9, .58, -.016), (21, .87, .086), (27, .972, .116),
            (39, .87, .071), (53, .9, .08), (68, .767, .119), (76, .74, .093), (89, .65, .056),
            (103, .85, .105), (118, .97, .158), (125, .87, .099),
            (137, .70, .074), (149, .63, -.026)))]
    yield 'abutment_bank', -18.659, -1.404, [
        Shell('bank', .24, (
            (-64, .48, -.032), (-54, .58, .085), (-45, .60, .127),
            (-40, .52, .11), (-28, .553, .182), (-18, .61, .17),
            (-9, .59, .093), (4, .62, .08), (13, .51, -.021)))]
    # A long-dry tide line beneath the torn curtain. Short of the south
    # casualty, the warning stripes are visible through two wide breaks.
    yield 'abutment_stripe', -.235, -13.008, [
        Shell('stripe', -.039, (
            (2.99, .042, -.015), (2.82, .086, .044), (2.76, .197, .143),
            (2.54, .138, .055), (2.30, .065, .027), (2.24, .039, -.018))),
        Shell('stripe', -.042, (
            (2.04, .063, -.014), (1.91, .174, .123), (1.78, .277, .155),
            (1.63, .254, .083), (1.52, .307, .057), (1.38, .226, .073),
            (1.26, .132, .029), (.98, .075, -.012))),
        Shell('stripe', -.029, (
            (.65, .041, -.020), (.53, .103, .031), (.47, .12, .076),
            (.36, .061, .043), (.16, .055, .029), (.09, .046, -.021)))]


def check_position(group, x, y, z):
    p = complex(x, z)
    name = group.name.removeprefix('abutment_')
    if name == 'stripe':
        local = p/WALL
        assert .08 < local.real < 3.01 and -.05 < local.imag < .35
    else:
        assert abs(p) < (.685 if name == 'bank' else 1.055)
    assert -.08 < y-bed(name, p) < .21
