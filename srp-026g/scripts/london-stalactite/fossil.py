"""Travertine casts of the last occupants of the garage. Local landmarks in cm."""
from dataclasses import dataclass
from math import cos, hypot, pi, sin, tau
from random import Random

import burials
from remains import add, cross, scale, sub, unit


# Width of a flowstone sleeve, a floor column or a drop at each height.
# The same vertical flutes persist through successive ridges of a deposit.
SLEEVE = ((0., .06), (.09, .61), (.23, .95), (.40, .88), (.60, 1.), (.79, .84), (.94, .53), (1., .07))
COLUMN = ((0., .35), (.08, 1.), (.23, .62), (.36, .72), (.44, .47), (.58, .48),
          (.70, .29), (.77, .31), (.91, .158), (1., .044))
DROP = ((0., .13), (.12, 1.), (.26, .69), (.51, .38), (.78, .24), (.94, .17), (1., .045))


@dataclass(frozen=True)
class Deposit:
    start: tuple
    end: tuple
    radius: float
    aspect: float
    profile: tuple
    phase: float


class Cast:
    def __init__(self, site):
        self.site = site
        self.rng = Random('fossil/' + site.name)
        self.shapes = []

    def at(self, point):
        # The west victim follows the sand slope. Only the bone landmarks
        # rotate with it. Runoff and the new towers follow world gravity.
        x, y, z = point
        pitch, yaw, roll = self.site.rotation
        y, z = y*cos(pitch)+z*sin(pitch), z*cos(pitch)-y*sin(pitch)
        x, z = x*cos(yaw)-z*sin(yaw), z*cos(yaw)+x*sin(yaw)
        x, y = x*cos(roll)+y*sin(roll), y*cos(roll)-x*sin(roll)
        return x*.01, self.site.position[1]+y*.01, z*.01

    def lay(self, a, b, r, aspect, profile):
        self.shapes.append(Deposit(a, b, .01*r, aspect, profile, self.rng.random()*tau))

    def coat(self, a, b, r, aspect=1.):
        """A layered shell clinging to a strip of cloth or a long bone."""
        r *= .72
        p, q = self.at(a), self.at(b)
        self.lay(p, q, r, aspect, SLEEVE)
        axis = unit(sub(q, p))
        u = unit(cross((0, 1, 0), axis))
        v = cross(axis, u)
        for i in range(4):
            angle = tau*(i+self.rng.uniform(-.22, .22))/4
            edge = add(scale(u, cos(angle)), scale(v, aspect*sin(angle)))
            start = add(p, scale(sub(q, p), self.rng.uniform(.03, .44)))
            end = add(p, scale(sub(q, p), self.rng.uniform(.59, .98)))
            self.lay(add(start, scale(edge, .006*r)), add(end, scale(edge, .007*r)),
                     self.rng.uniform(.29, .50)*r, .85, SLEEVE)

    def tower(self, p, r, height, count=7):
        """Stalagmite with a skirt of younger terraces in its splash zone."""
        r *= .78
        x, y, z = self.at(p)
        self.lay((x, y, z), (x+.001*r, y+.01*height, z-.0014*r), r, .84, COLUMN)
        for i in range(count):
            angle = tau*i/count + self.rng.uniform(-.23, .23)
            offset = r*self.rng.uniform(.62, 1.18)
            u, v = cos(angle)*offset*.01, sin(angle)*offset*.01
            h = height*(1.22-.38*offset/r)*self.rng.uniform(.39, 1.)
            self.lay((x+u*.53, y+height*.0004, z+v*.53),
                     (x+u, y+.01*h, z+v), r*self.rng.uniform(.23, .48), .79, COLUMN)

    def teeth(self, a, b, r, height, count):
        """Striated curtain with unequal pendants hanging off the lower lip."""
        p, q = self.at(a), self.at(b)
        self.lay(p, q, r*.92, .78, SLEEVE)
        for i in range(count):
            t = (i+self.rng.uniform(.13, .87))/count
            x, y, z = add(p, scale(sub(q, p), t))
            h = height*self.rng.uniform(.44, 1.12)*(.53+.47*sin(t*pi))
            self.lay((x, y+.002*r, z), (x+.001*r, y-.01*h, z-.0015*r),
                     r*self.rng.uniform(.68, 1.19), .82, DROP)

    def tear(self, eye, length, width):
        x, y, z = self.at(eye)
        self.lay((x, y+.009*width, z), (x, y-.01*length, z), width, .92, DROP)
        self.lay((x, y-.008*length, z), (x, y-.0106*length, z), width*.31, .87, SLEEVE)

    def crust(self, a, b, r, aspect=1.):
        self.lay(self.at(a), self.at(b), r, aspect, SLEEVE)

    def silt(self, a, b, width, top):
        # Low, uneven beds of cemented silt. Bury the underside in the
        # local slope and fit the top against a bone or a fold of cloth.
        height = top*.39
        self.crust((a[0], height, a[1]), (b[0], height, b[1]), width, (top-height)/width)


def west(c):
    # The knee, pelvis and trailing leg have set into the wet sand.
    c.coat((-46, 6, -25), (-33, 5, -63), 6.8)
    c.coat((-43, 6, -31), (-17, 12, -9), 6.1)
    c.coat((-12, 10, -5), (11, 6, -10), 12, 1.05)
    c.coat((11, 6, -8), (17, 6, -43), 6.5)
    c.coat((16, 5, -45), (20, 4, -78), 5.3)
    c.tower((-41, 2, -30), 11, 25)
    c.tower((-7, 3, -6), 13, 36, 10)
    c.tower((14, 3, -43), 7, 14, 4)
    c.teeth((-8, 18, 12), (-9, 17, 33), 2.4, 15, 7)
    c.tear((-3.7, 11.5, 68.7), 9, 1.5)
    # The shallow pool around the resting head has kept the imprint
    # of the cuff. Leave the thumb visible between the temple and wrist.
    c.silt((5, 76), (32, 73), 7.3, 3.1)
    c.silt((13, 81), (39, 72), 5.3, 2.8)
    c.silt((28, 70), (48, 69), 6.1, 3.4)
    c.coat((16, 4, 77), (36, 4, 70), 4.5)
    for x in (14, 17, 21, 26):
        c.tear((x, 6, 81-.29*x), 6, 1.2)
    # Fine banks caught in the hollows under each heel, the other elbow
    # and the last vertebra at the base of the overturned head.
    c.silt((12, -86), (25, -93), 5.4, 3.2)
    c.silt((-43, -71), (-28, -67), 4.7, 3.8)
    c.silt((-40, 17), (-32, 31), 4.3, 2.8)
    c.silt((-4, 47), (5, 61), 6.1, 6.4)
    c.crust((16, 5, 46), (24, 4, 51), 2.1)


def cargo(c):
    # The operator's left side has become a standing column. A comb
    # of little straws hangs below the elbow and across the knee.
    c.coat((-40, 4, -25), (-10, 9, -49), 8)
    c.coat((-38, 9, -22), (3, 10, -2), 9.5)
    c.coat((-36, 17, 9), (-10, 39, 13), 8.5)
    c.coat((-3, 14, 9), (0, 52, 13), 12, .87)
    c.tower((-16, 1, 6), 16, 69, 10)
    c.tower((-8, 33, 12), 11, 57, 8)
    c.tower((-34, 3, -23), 12, 27, 5)
    c.teeth((-40, 20, 10), (-18, 34, 11), 2.8, 25, 8)
    c.teeth((-19, 23, -38), (11, 16, -41), 3.4, 18, 8)
    c.teeth((5, 36, -1), (21, 33, 2), 2., 17, 6)
    c.tear((23, 74.5, 13.1), 16, 1.9)
    c.tear((27.1, 78.9, 16.5), 7, 1.3)
    # Fine soda straws bridge the operator's two open rows of teeth.
    # A heavier calcite bib has collected below them on the jacket.
    for i, length in enumerate((7, 11, 8, 10, 7, 5)):
        c.tear((22+i*1.35, 68+i*.46, 14-i*.18), length, .81)
    c.crust((18, 54, 7), (28, 61, 11), 2.85)
    c.teeth((18, 55, 7), (27, 60, 10), 1.4, 14, 5)
    # One palm has rolled open beside the radio lead. The broken cuffs
    # end in sediment below the wrists, leaving the fingers bare.
    c.silt((-64, -21), (-45, -14), 5.8, 8.)
    c.silt((-58, -24), (-45, -19), 3.7, 6.1)
    c.silt((38, -5), (42, -25), 6., 6.9)
    c.crust((39, 5, -9), (42, 6, -17), 2.2)
    c.silt((7, 6), (19, -13), 7., 6.)


def hub(c):
    # A heavier cascade overtook the guard from behind the high shoulder.
    c.coat((-22, 3, 22), (-16, 48, 34), 13)
    c.coat((-37, 22, 32), (-13, 46, 32), 8)
    c.coat((-45, 22, 33), (-61, 22, 21), 6)
    c.coat((-18, 36, -8), (-19, 15, -52), 7.4)
    c.coat((-24, 8, -62), (-17, 9, -38), 9.)
    c.coat((16, 7, -16), (39, 5, -25), 6.5)
    c.tower((-25, 0, 27), 15, 62, 9)
    c.tower((-19, 36, 30), 12, 67, 10)
    c.tower((-20, 1, -43), 11, 30)
    c.tower((-42, 3, 29), 8, 29)
    c.teeth((-58, 24, 22), (-31, 25, 32), 3.6, 22, 9)
    c.teeth((-8, 34, 20), (12, 27, 20), 2.7, 18, 6)
    # A veil over one temple, leaving the other eye and jaw bare.
    c.crust((-5, 70, 30), (-5, 63, 20), 4.5)
    c.crust((-4, 68, 23), (3, 74, 26), 5)
    c.teeth((-6, 65, 27), (-5, 62, 19), 1.95, 22, 5)
    c.tear((-3.2, 65, 18.3), 9, 1.6)
    # A shallow tongue of silt under the dropped sleeve and heel of the hand.
    c.silt((29, 34), (46, 22), 6.8, 10.)
    c.silt((38, 29), (56, 10), 5.1, 6.7)
    c.silt((51, 15), (66, 5), 4., 4.6)
    c.silt((1, 21), (18, 24), 6., 5.)


def south(c):
    # A petrified fringe along the exposed ribs, running down toward the
    # folded knees. Leave the loop of both arms open around the skull.
    c.coat((5, 15, -8), (8, 21, 28), 10, .81)
    c.coat((-8, 20, -4), (-38, 11, 5), 5.)
    c.coat((-40, 11, 4), (-26, 6, -34), 5.)
    c.coat((-41, 5, -15), (-22, 4, -49), 8.)
    c.tower((4, 2, -4), 14, 44, 8)
    c.tower((-37, 0, -19), 13, 30)
    c.tower((-2, 30, 45), 7.8, 29)
    # Each straw hangs from a separate rib. Keep the actual gaps between
    # the ribs open when looking down from the aisle.
    for rim, length in (
        ((-6.7, 23.4, 13.9), 9), ((-8.2, 22.6, 17.8), 14),
        ((-8.7, 23.2, 21.9), 12), ((-7.8, 20.3, 26.3), 8),
        ((-7.2, 26.6, 29.4), 15), ((-6.9, 22.2, 33.2), 8),
        ((-6.1, 26, 35.2), 10), ((-5.7, 24.1, 38.3), 6),
    ):
        c.tear(rim, length, 1.46)
    c.teeth((-40, 10, 4), (-19, 17, 1), 1.8, 14, 7)
    # Years of seepage have joined the cheek to the folded hands.
    c.tear((-2.8, 19, 65.7), 8, 1.5)
    c.crust((-6, 15, 58), (-9, 11, 70), 2.8)
    c.teeth((-8, 14, 59), (-10, 12, 69), 1.3, 14, 5)
    c.crust((-15, 3, 54), (-19, 4, 60), 2.3)
    c.silt((-10, 48), (-6, 58), 4.8, 5.6)
    c.silt((-20, 35), (-12, 41), 3.5, 3.9)
    c.silt((-44, 8), (-34, -9), 6.1, 7.5)
    c.silt((-31, -30), (-26, -48), 4.2, 4.7)
    c.silt((-23, -55), (-13, -48), 3.8, 3.6)


def wreck(c):
    # One side of the chest has split into a row of stone blades.
    c.coat((-48, 7, 21), (-22, 13, 6), 10)
    c.coat((-48, 6, 6), (-41, 6, -22), 6.5)
    c.coat((-11, 5, -4), (12, 11, -9), 11.)
    c.coat((23, 9, -5), (37, 6, -45), 7.8)
    c.coat((35, 7, -47), (55, 6, -82), 7.)
    c.tower((-42, 1, 9), 11, 45, 8)
    c.tower((-23, 14, 6), 7, 21, 5)
    c.tower((9, 2, -7), 12, 31)
    c.tower((36, 2, -44), 9, 18, 4)
    c.teeth((-33, 19, 24), (-10, 17, 12), 2.5, 15, 10)
    c.tear((-65.9, 9.7, 41.2), 9, 2.2)
    # Thin casts bridge the wrist and the gaps at the torn sleeves.
    c.crust((24, 5, 43), (33, 6, 42), 3.1)
    c.crust((-31, 6, -24), (-14, 6, -37), 4.3)
    c.crust((-6, 6, 36), (9, 5, 39), 4.9)
    # The drip found its way between the ribs. A thin second set has
    # built up inside the chest around the column rising from the floor.
    c.tower((-19, 0, 18), 6.7, 37, 4)
    for i in range(6):
        x, z = -32+i*3.3, 19-i*1.72
        c.crust((x, 22, z-6), (x+7, 26-i*.6, z+7), 1.73)
        c.tear((x+6, 25-i*.6, z+6), 13+i*1.15, 1.31)
    # The collar has rotted away between the shoulder and the loose skull.
    c.silt((-45, 28), (-62, 42), 7.4, 6.6)
    c.silt((-42, 34), (-54, 45), 4., 4.8)
    c.silt((16, 39), (35, 44), 4.8, 5.)


def east(c):
    # The furthest cast. The boots and hips are nearly swallowed. Narrow
    # columns have begun to push through the jacket and the open spine.
    c.coat((-79, 6, -63), (-52, 6, -54), 11.)
    c.coat((-62, 7, -60), (-26, 6, -34), 8.)
    c.coat((-31, 9, -38), (-10, 12, 1), 9.)
    c.coat((-15, 11, -6), (9, 7, -13), 13.)
    c.coat((-7, 6, -48), (1, 5, -84), 6.)
    c.coat((9, 4, 40), (22, 5, 53), 10.)
    c.tower((-69, 0, -63), 15, 30)
    c.tower((-30, 0, -39), 13, 47)
    c.tower((-15, 6, -11), 14, 53, 8)
    c.tower((19, 1, 46), 11, 42, 9)
    c.teeth((-3, 19, 13), (-4, 17, 40), 2.7, 17, 9)
    c.tear((-.5, 9.8, 82.7), 9, 1.75)
    # The receding water left four separate stone casts around the
    # resting fingers. The knuckles and the heel of the hand still show.
    c.silt((-85, 6), (-62, 11), 6., 3.8)
    c.silt((-75, 12), (-50, 20), 5.3, 4.4)
    c.silt((-51, 17), (-32, 26), 5., 5.7)
    for i, length in enumerate((14, 17, 18, 13)):
        z = 5+i*2.7
        c.crust((-70, 4, z), (-70-length, 3, z-i*.64), 1.69)
    c.crust((-67, 5, 13), (-55, 5, 20), 4.6)
    c.teeth((-58, 7, 15), (-47, 7, 21), 1.38, 6, 5)
    c.silt((3, 53), (6, 82), 7., 6.)
    c.silt((-1, 61), (4, 72), 4.1, 5.8)
    c.crust((-42, 5, 19), (-32, 6, 28), 2.6)


@dataclass(frozen=True)
class Crystal:
    start: tuple
    end: tuple
    radius: float
    phase: float
    last_lod: int

    def axes(self):
        d = sub(self.end, self.start)
        axis = unit(d)
        ref = (1, 0, 0) if abs(axis[1]) > .93 else (0, 1, 0)
        u = unit(cross(ref, axis))
        v = cross(axis, u)
        a = self.phase
        wide = scale(add(scale(u, cos(a)), scale(v, sin(a))), self.radius)
        thin = scale(cross(axis, wide), .56)
        return d, wide, thin

    def grow(self, mesh, lod):
        """Four split normals keep the chisel faces sharp under grazing light."""
        if lod > self.last_lod:
            return
        # Rhombic section, with a clipped shoulder on one side of the tip.
        d, wide, thin = self.axes()
        a = self.phase
        edges = (wide, thin, scale(wide, -1), scale(thin, -1))
        foot = [add(self.start, scale(e, .78)) for e in edges]
        shoulder = [add(add(self.start, scale(d, t)), e)
                    for e, t in zip(edges, (.75, .83, .91, .83))]
        for i in range(4):
            j = (i+1) % 4
            side = unit(sub(foot[j], foot[i]))
            normal = unit(cross(side, sub(shoulder[i], foot[i])))
            bitangent = cross(normal, side)
            k = len(mesh.points)
            for p, s, t in ((foot[i], 0, 0), (foot[j], 1, 0),
                            (shoulder[i], 0, .8), (shoulder[j], 1, .8),
                            (self.end, .5, 1)):
                # Run through the bright middle of the nacre texture so the
                # few emissive needles glint just above their shoulders.
                mesh.vertex(p, normal, side, bitangent,
                            (.48*cos(a)+.025*s, .49+.04*sin(a)+.254*t))
            mesh.indices.extend((k, k+1, k+2, k+2, k+1, k+3, k+2, k+3, k+4))


class Splinter(Crystal):
    """A secondary tooth emerging from the interior of a larger prism."""
    def grow(self, mesh, lod):
        if lod > self.last_lod:
            return
        if self.radius > .008:
            return super().grow(mesh, lod)
        d, wide, thin = self.axes()
        # Three cleavage planes meet inside the stem. Keep the two wide
        # edges, the narrow ridge and a distinct hard normal on each side.
        heel = scale(thin, -.66)
        edges = (add(wide, heel), scale(thin, 1.32), sub(heel, wide))
        turns = (.56, .64, .72)
        rim = [add(add(self.start, scale(d, t)), e) for t, e in zip(turns, edges, strict=True)]
        for i in range(3):
            j = (i+1) % 3
            side = unit(sub(edges[j], edges[i]))
            normal = unit(cross(side, d))
            tangent = cross(normal, side)
            k = len(mesh.points)
            for p, s, t in ((self.start, .5, 0), (rim[j], 1, turns[j]),
                            (rim[i], 0, turns[i]), (self.end, .5, 1)):
                mesh.vertex(p, normal, side, tangent,
                            (.48*cos(self.phase)+.025*s, .49+.04*sin(self.phase)+.254*t))
            mesh.indices.extend((k, k+1, k+2, k+2, k+1, k+3))


@dataclass(frozen=True)
class Rim:
    """A low sinter dam built up along the edge of a shallow runnel."""
    cast: Cast
    trace: tuple
    phase: float
    section: tuple

    def grow(self, mesh, lod):
        # Keep the stone and its matching luminous thread on one grid.
        steps = (3, 2, 1)[lod]
        n = steps*(len(self.trace)-1)
        rings = []
        profile = []
        for i in range(n+1):
            j = min(i//steps, len(self.trace)-2)
            a, b = self.trace[j:j+2]
            t = i/steps-j
            x, y, z, width = add(a, scale(sub(b, a), t))
            prev = self.trace[max(0, j-1)]
            after = self.trace[min(j+2, len(self.trace)-1)]
            tangent = add(scale(sub(b, prev), 1-t), scale(sub(after, a), t))
            normal = unit((tangent[2], 0, -tangent[0]))
            # Irregular scallops on a thin lip, grading into a broad foot
            # below the sand. The line of light follows the same contour.
            angle = self.phase + 2.67*i/steps
            lobe = .12*sin(angle)+.047*sin(2.83*angle)
            centre = add((x, 0, z), scale(normal, width*lobe))
            buried = .5+.37*cos(angle*1.83)+.13*sin(angle*.7)
            ring = []
            for side, h, depth in self.section:
                # The seam surfaces only through breaks in the crust.
                # Vary each bank separately down to the low outer ledge.
                spread = 1+lobe+.22*side*sin(3.47*angle+side)
                p = add(centre, scale(normal, side*width*spread))
                height = -3. if h < 0 else (h-depth*buried)*y*(1+lobe*.64)
                ring.append(self.cast.at((p[0], height, p[2])))
            rings.append(ring)
            profile.append((i/n, width))
        start = len(mesh.points)
        mesh.rings(rings, profile, self.phase, .14, .96, wrap=.14)
        for i in range(1, len(self.section)-1):
            mesh.indices.extend((start, start+i+1, start+i))


class Frostwork:
    """Fans of parallel and branching needles growing from a single fissure."""

    def __init__(self, cast):
        self.cast = cast
        self.rng = Random('frost/' + cast.site.name)
        self.stone = []
        self.glow = []

    def rim(self, *trace):
        # Local x, crest height, z, half-width in cm. The lee side is
        # scalloped and nearly vertical where the water ran over the lip.
        phase = self.rng.random()*tau
        stone = ((1.1, .32, .1), (.92, .54, .12), (.57, .48, .11), (.39, .87, .21),
                 (.18, 1., .08), (-.23, .95, .15), (-.48, .57, .22),
                 (-.91, .46, .06), (-1., -1., 0.), (1.1, -1., 0.))
        thread = ((.31, .87, .34), (.13, 1.12, .43), (-.21, 1., .26), (-.01, .63, .28))
        self.stone.append(Rim(self.cast, trace, phase, stone))
        self.glow.append(Rim(self.cast, trace, phase, thread))

    def gravel(self, x, z, span, count):
        """Split flakes and broken teeth at the foot of a dam on the sand."""
        for i in range(count):
            angle = self.rng.uniform(0, tau)
            distance = span*self.rng.random()**.5
            u, v = x + distance*cos(angle), z + distance*.73*sin(angle)
            height = self.rng.uniform(3., 8.)*(1-.45*distance/span)
            foot = self.cast.at((u, -1., v))
            top = self.cast.at((u+2*cos(angle), height, v+1.6*sin(angle)))
            r = self.rng.uniform(.012, .037)
            self.stone.append(Crystal(foot, top, r, angle, 0))

    def spray(self, root, reach, width, count, spread=.7, *, glints=()):
        """A twisted fan of prisms, with smaller offshoots on its flanks."""
        a = self.cast.at(root)
        d = sub(self.cast.at(add(root, reach)), a)
        axis = unit(d)
        u = unit(cross((1, 0, 0) if abs(axis[1]) > .95 else (0, 1, 0), axis))
        v = cross(axis, u)
        phase = self.rng.uniform(0, tau)
        for i in range(count):
            angle = phase + 2.4*i + self.rng.uniform(-.17, .17)
            radial = add(scale(u, cos(angle)), scale(v, sin(angle)))
            flare = (i/count)**.68
            direction = unit(add(axis, scale(radial, spread*flare)))
            length = hypot(*d) * (1.-.49*flare) * self.rng.uniform(.72, 1.16)
            r = width*.01*(1.-.45*flare)*self.rng.uniform(.71, 1.2)
            if i in glints:
                r *= 1.34
            step = scale(direction, length)
            tip = add(a, step)
            target = self.glow if i in glints else self.stone
            lod = 2 if i == 0 else 1 if i < 4 else 0
            target.append(Crystal(a, tip, r, angle, lod))
            if i % 3 == 1:
                continue
            for sign in (-1, 1):
                fork = add(a, scale(step, self.rng.uniform(.36, .72)))
                delta = add(step, scale(radial, sign*.61*length))
                end = add(fork, scale(delta, self.rng.uniform(.24, .45)))
                self.stone.append(Splinter(fork, end, r*.46, angle+sign, 0))


def frost(c):
    f = Frostwork(c)
    match c.site.name:
        case 'west':
            # Branches break through the flank below the exposed vertebrae.
            f.spray((-9, 17, 15), (-12, 9, -6), 1.15, 11, glints=(0, 3, 5))
            f.spray((-8, 15, 29), (-11, 6, 3), .87, 8, glints=(1, 4))
            f.spray((-7, 17, -7), (-6, 24, -9), 1.82, 16, .95)
            f.spray((-41, 12, -30), (-13, 14, 4), 1.5, 12)
            f.spray((22, 6, 77), (4, 9, 12), 1.05, 9, glints=(2,))
            f.spray((-2, 11, 68), (-5, 3, 3), .94, 5, glints=(0,))
            f.spray((12, 19, 32), (9, 6, 11), 1.07, 8, .52, glints=(0, 3))
            # The west leak descends the slope towards the car. A fan
            # of rims runs from under the spine, outside the bent arm
            # and out across the sand. The skull still rests in a hollow.
            f.rim((7, 18, 26, 5), (18, 11, 18, 8), (31, 5, 11, 13),
                  (46, 7, 9, 15), (57, 4, -2, 9), (61, .4, -26, 5))
            f.rim((39, 3, 10, 7), (47, 5, 22, 10), (67, 3, 28, 12),
                  (76, 1, 38, 6))
            f.rim((-10, 12, -5, 6), (-26, 5, 2, 9), (-42, 4, 2, 14),
                  (-53, 5, -12, 10), (-60, 2, -30, 11), (-79, 1, -41, 6))
            f.rim((25, 4, 76, 4), (38, 5, 84, 9), (43, 2, 98, 9),
                  (38, -.2, 110, 3))
            f.gravel(57, 14, 21, 16)
            f.gravel(-51, -5, 23, 13)
            f.gravel(38, 87, 12, 8)
        case 'cargo':
            # The drip line under the jaw runs down to a spur of collarbone.
            f.spray((21, 56, 8), (9, -7, -9), 1.23, 12, glints=(0, 1, 6))
            f.spray((24, 76, 17), (6, 4, -4), .92, 6, glints=(0,))
            f.spray((8, 35, 0), (10, 5, -12), 1.04, 10, glints=(1, 4))
            f.spray((-8, 62, 12), (-15, 23, -8), 1.95, 17, .94)
            f.spray((-15, 28, 4), (-3, 8, -15), 1.39, 9)
            f.spray((-33, 12, -23), (-12, 7, -10), 1.28, 11)
            f.rim((-12, 18, 5, 5), (-21, 9, -6, 8), (-39, 6, -12, 6),
                  (-52, 4, -22, 4), (-61, 2, -37, 1))
        case 'hub':
            # A split mineral crest hangs to one side of the cranium.
            f.spray((-4, 69, 24), (-4, 12, -6), 1.02, 12, .91, glints=(3, 6))
            f.spray((-3, 65, 20), (-2, -1, -6), 1.16, 5, glints=(0,))
            f.spray((4, 30, 20), (10, 6, -13), 1.32, 13, glints=(0, 1, 8))
            f.spray((-19, 63, 30), (-18, 19, -9), 2.1, 15, .95)
            f.spray((-32, 25, 30), (-14, 12, -7), 1.53, 12)
            f.spray((-20, 12, -45), (-6, 12, -14), 1.35, 10)
            f.rim((-24, 20, 27, 5), (-32, 10, 14, 9), (-34, 6, -5, 12),
                  (-29, 3, -20, 9), (-21, 1, -31, 5))
            f.gravel(-32, -12, 16, 9)
        case 'south':
            # Creeping frost on individual ribs, opening out towards the knees.
            f.spray((-7, 23, 14), (-7, 7, -11), 1.23, 12, glints=(0, 1, 7))
            f.spray((-8, 22, 18), (-9, 5, -6), .82, 7, glints=(3, 6))
            f.spray((-6, 24, 38), (-7, 6, 5), .79, 7, glints=(0,))
            f.spray((-2, 18, 66), (-6, 5, 3), .86, 5, glints=(0,))
            f.spray((-2, 43, 45), (3, 17, 10), 1.39, 15, .86)
            f.spray((-37, 10, -19), (-12, 13, -9), 1.74, 12, .93)
            f.spray((-9, 11, 65), (-6, 3, -9), .82, 6, .39, glints=(1, 4))
            f.rim((4, 28, 19, 4), (10, 17, 9, 6), (11, 10, -6, 7),
                  (7, 5, -24, 4), (-4, 1, -35, 1))
        case 'wreck':
            # Crossed needles behind a second, mineral rib cage.
            f.spray((-20, 22, 14), (3, 15, 10), 1.39, 15, glints=(0, 1, 5))
            f.spray((-29, 22, 18), (-6, 9, 7), .97, 8, glints=(0, 4))
            f.spray((-65, 10, 41), (-5, 2, 5), 1.02, 5, glints=(0,))
            f.spray((-42, 18, 10), (-11, 21, -6), 1.87, 16, .86)
            f.spray((9, 15, -7), (15, 11, 5), 1.35, 9)
            f.spray((28, 6, 42), (10, 6, 9), .93, 10)
            f.rim((-19, 15, 17, 6), (-16, 9, 30, 9), (-6, 8, 38, 6),
                  (8, 5, 41, 5), (20, 2, 38, 2))
        case 'east':
            # A half rosette in the hollow back and a trace at the wrist.
            f.spray((-3, 17, 27), (-10, 11, -7), 1.2, 12, .91, glints=(0, 1, 4))
            f.spray((-3, 17, 36), (-10, 10, 6), 1.09, 9, glints=(1, 5))
            f.spray((1, 10, 82), (-6, 2, 3), 1.07, 6, glints=(0,))
            f.spray((-63, 6, 15), (-7, 8, 9), .88, 8)
            f.spray((19, 21, 46), (11, 15, 8), 1.54, 14)
            f.spray((-15, 26, -11), (-8, 23, -11), 1.97, 15, 1.)
            f.spray((-30, 16, -39), (-13, 14, 2), 1.3, 10)
            f.rim((-13, 17, -10, 5), (-29, 8, -4, 11), (-44, 4, -7, 12),
                  (-58, 1, -18, 7))
            f.gravel(-48, -9, 18, 12)
    return f


def inclusions(name, x, z):
    site, = [s for s in burials.sites() if name == 'fossil_' + s.name]
    assert (x, z) == (site.position[0], site.position[2])
    yield from frost(Cast(site)).glow


def groups():
    designs = dict(west=west, cargo=cargo, hub=hub, south=south, wreck=wreck, east=east)
    for site in burials.sites():
        cast = Cast(site)
        designs[site.name](cast)
        cast.shapes.extend(frost(cast).stone)
        x, _, z = site.position
        yield 'fossil_' + site.name, x, z, cast.shapes


def grow(surface, shape, lod):
    if isinstance(shape, (Crystal, Rim)):
        shape.grow(surface, lod)
        return
    r, phase = shape.radius, shape.phase
    if r < (0., .027, .049)[lod]:
        return
    sides = (8, 5, 4)[lod] if r > .06 else (5, 4, 4)[lod]
    profile = shape.profile
    if lod or r < .042:
        step = 3 if lod == 2 else 2
        profile = profile[:-1:step] + profile[-1:]
    if not lod:
        # Spend the full section on the broad casts and the standing
        # towers. On a subsidiary tooth the middle neck is nearly on the
        # chord from .23 to .70. The wider ones retain their basal flare.
        if r < .028:
            sides = 4
        if shape.profile == COLUMN:
            if r < .042:
                profile = profile[:2] + profile[3:]
            elif r < .060:
                profile = tuple(COLUMN[i] for i in (0, 1, 3, 5, 6, 8, 9))
        elif shape.profile == SLEEVE:
            if r < .014:
                profile = profile[:3] + profile[-1:]
            elif .042 <= r < .060:
                profile = tuple(SLEEVE[i] for i in (0, 1, 2, 4, 6, 7))
    delta = sub(shape.end, shape.start)
    d = unit(delta)
    ref = (1, 0, 0) if abs(d[1]) > .93 else (0, 1, 0)
    u = unit(cross(ref, d))
    v = cross(d, u)
    rings = []
    for t, size in profile:
        centre = add(shape.start, scale(delta, t))
        ring = []
        for i in range(sides):
            a = tau*i/sides
            flutes = 1+.19*sin(a*3+phase+.57*t)+.083*cos(a*5-phase)+.064*cos(a+phase+14*t)
            radius = size*r*flutes
            ring.append(add(centre, add(scale(u, radius*cos(a)), scale(v, radius*shape.aspect*sin(a)))))
        rings.append(ring)
    # A millimetric cap at a pinched end need only meet at the axis.
    # Keep the full embedded base of every tower and the original facets
    # at the shoulders. The tip occupies the centre of its old UV edge.
    head = not lod and shape.profile != COLUMN and r*profile[0][1] <= .004
    tail = not lod and r*profile[-1][1] <= .005
    a, b = int(head), len(rings)-int(tail)
    start = len(surface.points)
    length = hypot(*delta)
    surface.rings(rings[a:b], profile[a:b], phase, r, length)
    if tail:
        # Replace the temporary fan over the last shoulder with its point.
        del surface.indices[-3*(sides-2):]
    mid = .5*(sin(phase)+min(1., .086+r*2.9))
    if head:
        tip = len(surface.points)
        surface.vertex(shape.start, scale(d, -1), u, scale(v, -1), (mid, .5*cos(phase)))
        for i in range(sides):
            surface.indices.extend((tip, start+i+1, start+i))
    else:
        for i in range(1, sides-1):
            surface.indices.extend((start, start+i+1, start+i))
    if tail:
        end = start+(b-a-1)*(sides+1)
        tip = len(surface.points)
        surface.vertex(shape.end, d, u, v, (mid, .5*cos(phase)+min(2., .075+length*.83)))
        for i in range(sides):
            surface.indices.extend((end+i, end+i+1, tip))


def check_position(group, x, y, z):
    assert hypot(x, z) < 1.28 and .37 < y < 1.75, (group.name, x, y, z)
