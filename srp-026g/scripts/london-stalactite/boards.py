"""Broken packing cases in the seven underground stacks.

The London ports have identical vertices but order the triangles and
instances differently. Use local vertex spans and world-space pivots, so
neither the common outdoor model nor either collision table is changed.
"""
from dataclasses import dataclass
from enum import Enum
from math import cos, dist, isfinite, sin, sqrt, tau
from random import Random
import struct

import bcw
from blackout import PORTS
from lift import decode


# The intact box has 22 pieces. Each span below contains one plywood
# face and its own braces. The lid, feet, four corner posts and bottom
# frame stay exactly as built, including on the tipped north case.
class Side(Enum):
    def __init__(self, outward, ranges):
        self.outward = outward
        self.ranges = ranges
        self.half = .49 if outward.real else 1.004
        self.skin = 1.052 if outward.real else .534

    LEFT = (-1+0j, ((230, 282), (142, 170), (118, 130)))
    RIGHT = (1+0j, ((330, 374), (202, 230), (134, 146)))
    BACK = (-1j, ((106, 182), (70, 110), (70, 86)))
    FRONT = (1j, ((374, 442), (230, 270), (146, 174)))

    def point(self, q, depth):
        p = .00667+self.outward*complex(self.skin+depth, -q.real)
        return p.real, q.imag, p.imag


@dataclass(frozen=True)
class Break:
    side: Side
    centre: complex  # fraction along face, absolute height in local metres
    radius: float


@dataclass(frozen=True)
class Split:
    """A sloping pressure seam still held together by a long batten."""
    side: Side
    centre: complex
    slope: float


@dataclass(frozen=True)
class Case:
    name: str
    position: tuple[float, float, float]
    breaks: tuple[Break | Split, ...]


def cases():
    left, right, back, front = Side
    # The radio shelter. Preserve a backing behind the seated operator.
    yield Case('receiver', (-11.916, .581, 13.081),
               (Break(back, -.41+.75j, .37), Break(front, -.22+.76j, .31)))
    yield Case('receiver_lid', (-12.009, 1.787, 13.069),
               (Break(front, .35+.38j, .42), Break(back, .16+.52j, .27),
                Break(left, .21+.7j, .19), Split(right, .31+.76j, -.33)))
    yield Case('radio', (-14.071, .581, 11.09),
               (Break(right, -.23+.53j, .29), Break(front, .51+.82j, .3)))
    yield Case('fallen', (-12.100, 1.217, 11.295),
               (Break(right, .26+.76j, .36), Break(back, -.2+.31j, .29),
                Break(left, .04+.57j, .22), Split(front, -.14+.55j, .51)))
    # West and north returns. Crushed lower slats under the joints.
    yield Case('elbow_base', (-12.373, .607, -2.242),
               (Break(right, .07+.39j, .27), Break(back, -.51+.68j, .34),
                Split(front, .23+.74j, -.58), Split(left, -.24+.38j, .22)))
    yield Case('elbow', (-12.368, 1.824, -2.36),
               (Break(left, .24+.54j, .28), Break(right, -.36+.76j, .2),
                Break(back, .36+.42j, .38), Split(front, -.28+.38j, .18)))
    yield Case('return_base', (6.224, .58, 6.016),
               (Break(front, .1+.49j, .4), Break(back, -.42+.75j, .28)))
    yield Case('return', (6.012, 1.808, 6.094),
               (Break(front, -.39+.62j, .29), Break(right, .14+.89j, .23), Break(back, .49+.46j, .34)))
    # Opposite shelves of the wells. Leave the pan, pitcher and
    # canister on solid timber. Split the panel below the overflowing lip.
    yield Case('collector', (7.462, .579, -4.726),
               (Break(right, .27+.59j, .32), Break(front, -.31+.37j, .34),
                Split(back, -.32+.62j, .45), Split(left, -.04+.69j, -.25)))
    yield Case('catch_pan', (8.875, .581, -2.777),
               (Break(back, .32+.63j, .47), Break(left, -.08+.86j, .21), Break(front, .39+.43j, .29)))
    yield Case('crossing', (7.889, 1.789, -3.862),
               (Break(left, -.16+.52j, .33), Break(right, -.21+.45j, .31),
                Break(front, -.4+.75j, .4), Split(back, .12+.42j, -.63)))
    yield Case('south_base', (7.149, .584, -11.978),
               (Break(left, .33+.8j, .29), Break(front, .35+.71j, .39), Break(back, -.36+.44j, .22)))
    yield Case('south', (7.149, 1.801, -11.984),
               (Break(back, .11+.53j, .45), Break(left, -.22+.42j, .27), Break(front, -.17+.49j, .24)))
    # The two makeshift ramp barricades, split towards the breach.
    yield Case('carrier', (21.514, .497, -11.587),
               (Break(back, .47+.79j, .29), Break(right, .06+.66j, .28)))
    yield Case('jugs', (23.713, .495, -12.341),
               (Break(left, .32+.5j, .27), Break(back, -.32+.72j, .43), Split(right, .08+.42j, .32)))
    yield Case('carriage', (22.566, 1.713, -11.978),
               (Break(left, -.17+.62j, .35), Break(right, .22+.46j, .26), Break(back, .25+.48j, .3)))
    yield Case('cans', (24.896, .621, -8.094),
               (Break(front, -.52+.58j, .33), Break(back, .35+.78j, .3),
                Split(right, -.28+.63j, .37)))
    yield Case('barrier', (26.692, .643, -8.026),
               (Break(left, .02+.71j, .34), Break(front, -.4+.46j, .38)))
    yield Case('barrier_lid', (26.001, 1.872, -8.33),
               (Break(front, .18+.41j, .46), Break(right, -.17+.71j, .28), Break(left, -.12+.8j, .24)))


def original(port):
    return f'ported/{port}/props/box/woodbox_cargo_big_01'


def model_name(port, case):
    return f'level/09/srp/{port}/depot_{case.name}'


def edits(port):
    source = original(port)
    result = []
    for case in cases():
        name = model_name(port, case)
        result.append({'list': 'render_visuals', 'where': {'position': list(case.position), 'lib_name': source},
                       'from': {'visual_name': source}, 'to': {'visual_name': name, 'lib_name': name}})
    return result


def rect(u, v, length, width):
    return ((u, v), (u+length, v), (u+length, v+width), (u, v+width))


def quad(mesh, a, b, c, d, texture, *, grain_edge=None):
    # The stock cargo atlas is 1024 square. A separate tangent frame at
    # every cut keeps the torn fibres sharp under a grazing light.
    from make_pack import cross, difference, unit
    tangent = unit(difference(b, a))
    normal = unit(cross(tangent, difference(d, a)))
    if texture[1][0] < texture[0][0]:
        tangent = tuple(-x for x in tangent)
    bitangent = unit(cross(normal, tangent))
    start = len(mesh.points)
    # Adjacent front strips follow the same piece of wood. The last
    # strip's a,b form this one's d,c, including their grain coordinates.
    # Never join across a bevel, the sawn end, or an exposed return.
    count = 4 if grain_edge is None else 2
    for p, (u, v) in zip((a, b, c, d)[:count], texture[:count], strict=True):
        mesh.vertex(p, normal, tangent, bitangent, (u/1024, v/1024))
    ci, di = (start+2, start+3) if grain_edge is None else (grain_edge+1, grain_edge)
    mesh.indices.extend((start, start+1, ci, start, ci, di))
    return start


# Measured clear strips of wood within the native atlas. Stay off the
# baked straps, joints and crossed shadows. The lower, wet edges have
# lost most of their paint. The battens retain patches of chalky white.
BARE = ((23, 12, 424, 77), (25, 100, 417, 155), (508, 98, 887, 151),
        (16, 351, 584, 542))
CHALK = ((29, 175, 704, 211), (643, 322, 924, 377),
         (497, 13, 887, 72), (655, 501, 931, 559))
STAIN = ((24, 222, 709, 257), (12, 282, 572, 330), (517, 112, 891, 148),
         (17, 446, 590, 543))


@dataclass(frozen=True)
class Grain:
    start: complex
    axis: complex
    origin: complex
    along: float
    across: float

    def uv(self, p):
        # Both broken halves use one unbroken piece of grain. In
        # particular the U at a long splinter must exceed the U at its
        # shoulder. Mapping every tip to one U produces chevron scars.
        q = (p-self.start)*self.axis.conjugate()
        return self.origin.real+q.real*self.along, self.origin.imag+q.imag*self.across


def sawn(a, b, width, seed, stock):
    rng = Random(seed)
    length = abs(b-a)
    lo, top, hi, bottom = stock
    along = min((hi-lo)/length, rng.uniform(270., 346.))
    across = min((bottom-top)/width, along)
    u = rng.uniform(lo, hi-length*along)
    v = rng.uniform(top+width*across/2, bottom-width*across/2)
    if rng.random() < .5:
        u += length*along
        along, across = -along, -across
    return Grain(a, (b-a)/length, complex(u, v), along, across)


def spike(mesh, side, centre, depth, angle):
    # Square-headed iron nail with a slightly raised, rusted crown.
    # Bury the shank in the pinned end of the cleat.
    head, foot = [], []
    for q in (-1-1j, 1-1j, 1+1j, -1+1j):
        axis = q*angle
        head.append(side.point(centre+axis*.006, depth+.006))
        foot.append(side.point(centre+axis*.010, depth-.009))
    quad(mesh, *head, rect(865, 314, 4, 4))
    for j in range(4):
        quad(mesh, foot[j-1], foot[j], head[j], head[j-1], rect(223, 840, 6, 3))


class Timber(Enum):
    PLANK = 'plank'
    SOAKED = 'soaked'
    BRACE = 'brace'


def timber(mesh, side, a, b, width, depth, tear, seed, lod, grain, kind):
    rng = Random(seed)
    run = (b-a)/abs(b-a)
    across = -1j*run
    thickness = rng.uniform(.033, .039) if kind is Timber.BRACE else rng.uniform(.021, .03)
    # Let loose ends spring away from the split or buckle back under
    # pressure. A brace rests on the sheathing, nailed at the rim.
    if kind is Timber.BRACE:
        peel = rng.uniform(-.019, .006)
    elif kind is Timber.SOAKED:
        peel = rng.uniform(-.079, -.023) if tear else rng.uniform(-.022, .003)
    elif tear:
        peel = rng.uniform(-.081, .046)
    else:
        peel = rng.uniform(-.011, .006)
    cupping = rng.uniform(-.005, .006)
    slope = rng.uniform(-.58, .48)
    peak = rng.uniform(.19, .8)
    sliver = rng.uniform(.025, .09)
    # Tear along a single line of grain, with an irregular step where
    # the fibre pulled free. A handful of boards snapped almost flush.
    relief = rng.choice((.1, .32, .54, .71))
    bevel = .005/width
    cuts = [(0., 0.), (1., 0.)]
    if tear and lod < 2:
        if kind is Timber.BRACE:
            # A cleat splits into two different lengths where the
            # nail held firm. Leave the long, lifted fibre at its heel.
            cuts[1:1] = [(peak-sliver, -.51), (peak, .54)]
            if not lod:
                cuts.insert(1, (peak-1.4*sliver, -.13))
                cuts.insert(-1, (peak+sliver, .43))
        elif kind is Timber.SOAKED:
            # A broad missing tongue, soft on the damp side of a joint.
            cuts[1:1] = [(peak-sliver, -.48), (peak+sliver, .23)]
            if not lod:
                cuts.insert(2, (peak, -.25))
        elif relief > .4:
            cuts[1:1] = [(peak, relief), (peak+sliver, -.39)]
            if not lod:
                cuts.insert(1, (peak-sliver, -.09))
        else:
            # A crushed end with a short step across the grain.
            cuts[1:1] = [(peak-sliver, -.23), (peak, relief)]
    if not lod:
        cuts.insert(1, (bevel, 0.))
        cuts.insert(-1, (1.-bevel, 0.))

    strips = []
    for f, tooth in cuts:
        offset = (f-.5)*width*across
        p = a+offset
        q = b + offset + run*tear*(slope*(f-.5)+tooth)
        q = complex(max(-side.half, min(side.half, q.real)), max(.081, min(1.201, q.imag)))
        lip = -.004 if not lod and f in (0., 1.) else 0.
        twist = .016*(f-.5) if kind is Timber.SOAKED else 0.
        if kind is Timber.BRACE:
            twist = .016*tooth
        tip = max(-.096, min(.046, depth+peel+cupping*4*f*(1-f)+twist))
        # The back of the torn end has lost a little more soft grain.
        setback = min(.016, tear*.13)*(1.+tooth)
        strips.append((side.point(p, depth+lip), side.point(q, tip+lip),
                       side.point(q-run*setback, tip-thickness), side.point(p, depth-thickness),
                       grain.uv(p), grain.uv(q)))
    previous = None
    for i, (left, right) in enumerate(zip(strips, strips[1:])):
        # The outer 5 mm bevels need separate normals under a grazing
        # light. Leave the first full strip independent of each bevel.
        if not lod and i in (1, len(strips)-2):
            previous = None
        previous = quad(mesh, right[0], right[1], left[1], left[0],
                        (right[4], right[5], left[5], left[4]), grain_edge=previous)

    # The inner panel closes the entire packing case. Only the raised
    # braces and the tipped lid expose the backs of their splinters.
    # Beyond 13 m the shallow board returns subtend about two pixels.
    # Retain the outline of every broken tooth, even on the thin sheets.
    raised = kind is Timber.BRACE or side is Lid
    detail = lod == 0 or (lod == 1 and raised)
    if detail and tear:
        for left, right in zip(strips, strips[1:]):
            end = rect(44+seed*19, 229, dist(left[1], right[1])*290, 9)
            quad(mesh, left[1], right[1], right[2], left[2], end)
            if not lod and raised:
                quad(mesh, left[3], left[2], right[2], right[3], rect(38, 986, abs(b-a)*283, 8))
    if detail or side is Lid:
        edge = rect(23, 229, abs(b-a)*278, thickness*272)
        quad(mesh, *strips[0][:4], edge)
        quad(mesh, *reversed(strips[-1][:4]), edge)
    if kind is Timber.BRACE and not lod:
        left, right = strips[0], strips[-1]
        quad(mesh, right[0], left[0], left[3], right[3], rect(49, 104, 29, 11))
        contact = min(.072, abs(b-a)*.32)
        nail_depth = depth+peel*contact/abs(b-a)
        spike(mesh, side, a+run*contact, nail_depth, run*complex(cos(seed), sin(seed)))


def spar(mesh, side, centre, width, height, lean, seed, lod, *, luminous=False):
    # The mineral has pushed up through the old split. The base is
    # buried in the dark inner lining and the point stops at the frame.
    rings = []
    profile = ((0., 1.), (.55, .81), (1., .042))
    if lod:
        profile = (profile[0], profile[-1])
    sides = (5, 4, 3)[lod]
    for t, r in profile:
        ring = []
        for j in range(sides):
            a = seed - tau*j/sides
            offset = width*r*cos(a) + lean*t
            depth = (-.056 + .101*t if luminous else -.124 + .155*t) + width*.67*r*sin(a)
            ring.append(side.point(centre+complex(offset, height*t), depth))
        rings.append(ring)
    mesh.rings(rings, profile, seed, width, height, wrap=seed % 1 if luminous else None)


# Expose a pair of facets through the wettest ruptures. Offsets measured
# along the panel from the break, avoiding spillways and the seated body.
GLINTS = {
    'collector': {Side.RIGHT: -.136, Side.BACK: .015},
    'crossing': {Side.BACK: -.018},
    'catch_pan': {Side.BACK: -.266},
    'receiver_lid': {Side.FRONT: .125},
    'return_base': {Side.FRONT: -.075},
    'elbow': {Side.LEFT: .064},
    'south': {Side.BACK: -.133},
    'barrier': {Side.FRONT: .078},
    'jugs': {Side.BACK: -.07},
}


# The largest openings have a second generation of short points growing
# inward from the torn edge. Each entry gives the root relative to the
# break, reach, and spread of one row. The centre remains in shadow.
LININGS = {
    ('return_base', Side.FRONT): ((.042+.316j, -.071-.211j, .218),
                                  (-.016-.278j, .082+.151j, .149)),
    ('barrier', Side.FRONT): ((-.125+.219j, .078-.155j, .152),),
    ('jugs', Side.BACK): ((.216+.022j, -.194+.068j, .174),),
    ('carrier', Side.BACK): ((-.142+.082j, .119-.039j, .107),),
    ('receiver', Side.FRONT): ((.099+.121j, -.067-.117j, .111),),
    ('catch_pan', Side.BACK): ((.034-.335j, -.029+.188j, .218),),
    ('receiver_lid', Side.FRONT): ((-.184+.072j, .161-.078j, .155),),
}


def geode(mesh, side, base, reach, spread, seed, lod):
    rng = Random(seed)
    axis = 1j*reach/abs(reach)
    offsets = (0., -.28, .34, -.47, .14, -.13, .48)
    for u in offsets[:(7, 4, 2)[lod]]:
        root = base + axis*u*spread
        scale = (1.-.91*abs(u))*rng.uniform(.76, 1.21)
        vector = reach*scale + axis*rng.uniform(-.041, .041)
        width = rng.uniform(.033, .071)*scale
        phase = rng.uniform(0., tau)
        # A broad shoulder and unequal short terminal facets distinguish
        # these from the slender spires in the middle of the rupture.
        profile = ((0., 1.), (.76, .86), (1., .08))
        rings = []
        sides = (5, 4, 3)[lod]
        for t, r in profile:
            ring = []
            for j in range(sides):
                a = phase+tau*j/sides
                p = root + t*vector + width*r*complex(cos(a), .79*sin(a))
                depth = -.124 + .163*t + .016*sin(a)*(1.-t)
                ring.append(side.point(p, depth))
            rings.append(ring)
        mesh.rings(rings, profile, phase, width, abs(vector))


class Lid:
    # Local plane in the recessed top of the tilted radio case.
    half = .972

    @staticmethod
    def point(p, depth):
        return .0067+p.real, 1.217+min(depth, .024), .64-p.imag


def fallen_lid(wood, lod):
    # Two thin patch boards under the old rim. One fractured when
    # the case fell with its long axis resting against the next crate.
    for h, width, stock, seed in ((.42, .167, STAIN[0], .37), (.59, .156, BARE[3], 1.91)):
        a, b = complex(-.972, h), complex(.972, h)
        grain = sawn(a, b, width, seed, stock)
        if h < .5:
            timber(wood, Lid, a, b, width, .013, 0., seed, lod, grain, Timber.PLANK)
        else:
            for start, direction in ((a, -1), (b, 1)):
                end = complex(-.392+.063*direction, h)
                timber(wood, Lid, start, end, width, .016, .106, seed+direction,
                       lod, grain, Timber.PLANK)
        if not lod:
            for end in (-.88, .88):
                spike(wood, Lid, complex(end, h+.018), .014, complex(cos(end), sin(end)))


def collapse(wood, stone, pearl, case, breach, lod):
    side = breach.side
    rng = Random(f'{case.name}/{side.name}')
    w = side.half
    x, y = breach.centre.real*w, breach.centre.imag
    lining = LININGS.get((case.name, side), ())
    # Close the entire opening. The real case is still hard cover and
    # must not show a target or admit daylight through either face.
    # Dark inner boards run across the fracture. Keep their grain at
    # a plausible scale even through the widest openings.
    rows = (5, 2, 1)[lod]
    for i in range(rows):
        y0, y1 = .091+1.106*i/rows, .091+1.106*(i+1)/rows
        for left, right in ((-w, 0.), (0., w)):
            uv = rect(752, 182+i%3*9, 181, 41)
            if lining:
                # Expose brown backing timber, less bleached than the
                # outer face. The broken rim still casts a dark line.
                uv = rect(42+86*i, 225, 268, 32)
            quad(wood, *(side.point(complex(a, h), -.109) for a, h in
                         ((left, y0), (right, y0), (right, y1), (left, y1))),
                 uv)

    # Each course breaks separately. In some cases the planks are
    # horizontal, in others vertical. The two intact ends are fixed
    # to the inside of the original frame, on opposite sides of the gap.
    across = rng.choice((1., 1j)) if isinstance(breach, Break) else 1j
    if across == 1.:
        start, span, low, high, hit, split = -w, 2*w, .118, 1.176, x, y
    else:
        start, span, low, high, hit, split = .118, 1.058, -w, w, y, x
    count = round(span/rng.uniform(.137, .222))
    pitch = span/count
    bias = rng.uniform(-.72, .72)
    # Each board came from a different part of a sawn log. Preserve
    # the stock strip through the break, but avoid the same knot coming
    # round again a few boards later on a long run of upright slats.
    saw = Random(f'{case.name}/{side.name}/mill')
    recent = []
    cuts = [start]+[start+(i+saw.uniform(-.135, .135))*pitch for i in range(1, count)]
    cuts.append(start+span)
    for i in range(count):
        u = (cuts[i]+cuts[i+1])*.5
        size = cuts[i+1]-cuts[i]-rng.uniform(.004, .011)
        depth = rng.uniform(-.019, .008)
        a, b = across*u + (1j/across)*low, across*u + (1j/across)*high
        seed = rng.random()*tau
        soaked = (case.position[1] < .7 and max(a.imag, b.imag) < .43 or
                  abs(u-hit) < .24 and case.name in ('catch_pan', 'collector', 'crossing', 'jugs'))
        kind = Timber.SOAKED if soaked else Timber.PLANK
        stock = STAIN if soaked else BARE+CHALK+STAIN[:2]
        choices = [s for s in stock if s[2]-s[0] > abs(b-a)*188]
        last = min(len(choices)-1, 6)
        section = saw.choice([s for s in choices if s not in recent[-last:]] or choices)
        recent.append(section)
        grain = sawn(a, b, size, seed, section)
        if isinstance(breach, Split):
            hinge = split + (u-hit)*breach.slope + rng.uniform(-.041, .041)
            half = .013 + max(0., .41-abs(u-hit))*rng.uniform(.101, .26)
            tear = .056 + half*.63
        else:
            fraction = (u-hit)/breach.radius
            if abs(fraction) > 1.:
                timber(wood, side, a, b, size, depth, 0., seed, lod, grain, kind)
                continue
            half = breach.radius*sqrt(1.-fraction**2)*rng.uniform(.43, .95)
            hinge = split + (u-hit)*bias
            tear = min(.225, .071+half*.77)
        for anchor, edge in ((a, hinge-half), (b, hinge+half)):
            if low+.056 < edge < high-.056:
                tip = across*u + (1j/across)*edge
                timber(wood, side, anchor, tip, size, depth,
                       min(tear, abs(anchor-tip)*.79), seed+edge, lod, grain, kind)

    # The battens fail at a different height to the thin sheathing.
    # A short nail-bound stub and a hanging length break up the old X.
    sign = rng.choice((-1, 1))
    a, b = complex(-w+.044, .124), complex(w-.044, 1.165)
    if sign < 0:
        a, b = complex(a.real, b.imag), complex(b.real, a.imag)
    for anchor, other in ((a, b), (b, a)):
        if isinstance(breach, Split):
            span = .59 if anchor == a else .23
        else:
            span = rng.uniform(.12, .43)
        tip = anchor + (other-anchor)*span
        tip += complex(0, rng.uniform(-.108, .025))
        seed = rng.random()*tau
        stock = Random(seed).choice((CHALK[0], CHALK[2], BARE[0], BARE[1], STAIN[0]))
        grain = sawn(anchor, tip+.14*(tip-anchor)/abs(tip-anchor), .089, seed, stock)
        timber(wood, side, anchor, tip, .089, .031, min(.197, abs(tip-anchor)*.61),
               seed, lod, grain, Timber.BRACE)
    if case.name == 'barrier' and side is Side.FRONT:
        # A cropped piece of the original yellow freight stencil on a
        # second-hand repair. Keep this board out from under the mug.
        a = .975+.741j
        grain = Grain(a, 1., 45+803j, -326., -285.)
        timber(wood, side, a, .058+.722j, .163, .034, .078, 4.81, lod, grain, Timber.BRACE)
    if isinstance(breach, Split):
        for i in range((4, 3, 1)[lod]):
            u = rng.uniform(-.24, .24)
            base = complex(x+u*breach.slope, y+u)
            spar(stone, side, base, .061, .197, .143*breach.slope, rng.random()*tau, lod)
    else:
        r = breach.radius
        for i in range((8, 4, 2)[lod]):
            offset = r*rng.uniform(-.84, .84)
            width = rng.uniform(.033, .093)
            base = max(.131, y-r*.59 + rng.uniform(-.08, .08))
            rise = min(1.137-base, r*rng.uniform(.59, 1.67))
            spar(stone, side, complex(x+offset, base), width, rise,
                 rng.uniform(-.094, .094), rng.random()*tau, lod)

    for root, reach, spread in lining:
        geode(stone, side, complex(x, y)+root, reach, spread, root.real+spread, lod)
    offset = GLINTS.get(case.name, {}).get(side)
    if offset is not None:
        slope = breach.slope if isinstance(breach, Split) else bias*.59
        base = complex(x+offset-.12*slope, y-.122)
        spar(stone, side, base, .079, .228, .21*slope, bias, lod)
        spar(pearl, side, base+.084j, .023, .173, .21*slope+.022, bias, lod, luminous=True)
        if lod < 2:
            # At 56 mm behind the face the host prism is 44% of the
            # way to its tip. Keep the smaller glint sunk into its axis
            # when the prism loses its shoulder at middle distance.
            joint = .44*complex(.21*slope, .228)
            spar(pearl, side, base+joint, .014, .153-joint.imag,
                 .11*slope-.060-joint.real, -bias, lod, luminous=True)


def materials(case, port):
    from make_pack import MATERIAL, WELL
    from spectrum import Deposit
    yield 'wood', f'ported/{port}/props/box/woodbox_cargo_big'
    yield 'stone', WELL if case.name in GLINTS else MATERIAL
    if case.name in GLINTS:
        yield 'pearl', Deposit.MILK.path


def source_levels(packs, port):
    root = packs/PORTS[port]/'files'/'models'/(original(port)+'.model')
    for prefix, expected in zip(('', 'lod1_', 'lod2_'), (548, 340, 260), strict=True):
        data = root/'render'/(prefix+'woodbox_cargo_big_01_s')/'converted_model'
        vertices, faces = decode(data.read_bytes(), 28)
        assert len(vertices) == expected
        yield vertices, faces


def lower_rail(vertex, case):
    # Stacked boxes share an identical X-shaped paint scar on both
    # rails. Change just the UVs of the outer lower long faces, keeping
    # every stock joint, support and tangent frame at all three LODs.
    _, y, z, u, v = struct.unpack('<3f12x2e', vertex)
    if y > .142 or abs(z) < .58 or vertex[12] not in (0, 255):
        return vertex
    left = 1379 if z > 0 else 355
    rng = Random(case.name+('/front' if z > 0 else '/back'))
    a, b = rng.choice(((24, 178), (22, 222), (13, 291), (18, 464)))
    width = rng.uniform(464., 548.)
    a += rng.uniform(0., 565.-width)
    return vertex[:24] + struct.pack('<2e', (a+(u*1024-left)*width/669)/1024,
                                     (b+(v*1024-942)*.87)/1024)


@dataclass(frozen=True)
class Damaged:
    case: Case
    port: str
    levels: tuple

    @property
    def model(self):
        return model_name(self.port, self.case)

    def surfaces(self, lod):
        from make_pack import Surface
        vertices, faces = self.levels[lod]
        removed = set()
        for breach in self.case.breaks:
            removed.update(range(*breach.side.ranges[lod]))
        wood, stone, pearl = Surface(), Surface(), Surface()
        retained = {}
        for i, vertex in enumerate(vertices):
            if i not in removed:
                retained[i] = len(wood.points)
                wood.points.append(struct.unpack_from('<3f', vertex))
                wood.vertices.extend(lower_rail(vertex, self.case))
        for tri in faces:
            if tri[0] in removed:
                assert all(i in removed for i in tri)
            else:
                wood.indices.extend(retained[i] for i in tri)
        for breach in self.case.breaks:
            collapse(wood, stone, pearl, self.case, breach, lod)
        if self.case.name == 'fallen':
            fallen_lid(wood, lod)
        meshes = dict(wood=wood, stone=stone, pearl=pearl)
        for name, material in materials(self.case, self.port):
            yield name, material, meshes[name]


def build_files(packs):
    from make_pack import model
    files = {}
    for port in PORTS:
        levels = tuple(source_levels(packs, port))
        for case in cases():
            group = Damaged(case, port, levels)
            for part, blob in model(group):
                files[f'models/{group.model}.model/{part}'] = blob
    return files


def check_files(packs, files):
    for port in PORTS:
        levels = tuple(source_levels(packs, port))
        for case in cases():
            root = f'models/{model_name(port, case)}.model/'
            settings = bcw.loads(files[root+'settings'])
            assert not settings['collision_enabled'] and not settings['walker_collision_enabled']
            previous = None
            for lod, (stock, _) in enumerate(levels):
                names = settings['lod_hierrarchy'][f'LOD{lod}']['surfaces']
                count = 0
                for name, (_, material) in zip(names, materials(case, port), strict=True):
                    assert settings['material_settings'][name]['material_name'] == material
                    vertices, triangles = decode(files[root+'render/'+name+'/converted_model'], 28)
                    assert 0 < len(vertices) < 65536 and max(max(t) for t in triangles) < len(vertices)
                    count += len(triangles)
                    for v in vertices:
                        x, y, z, u, t = struct.unpack('<3f12x2e', v)
                        assert all(isfinite(a) for a in (x, y, z, u, t))
                        assert -1.15 < x < 1.163 and -.003 < y < 1.254 and abs(z) < .588
                    if name.endswith('wood'):
                        # The complete top, floor and runners must still
                        # carry the next crate, the vessels and the crust.
                        end = 106 if lod == 0 else 70
                        retained = len(stock) - sum(b.side.ranges[lod][1]-b.side.ranges[lod][0]
                                                    for b in case.breaks)
                        assert vertices[:end] == stock[:end]
                        assert vertices[retained-end:retained] == [lower_rail(v, case) for v in stock[-end:]]
                assert previous is None or count < previous
                previous = count


def check_project(project, port):
    stock = original(port)
    for case in cases():
        name = model_name(port, case)
        render, = (v for v in project['render_visuals'] if v['lib_name'] == name)
        assert render['visual_name'] == name and dist(render['position'], case.position) < .001
        collisions = [o for o in project['collision_objects'] if o['lib_name'].startswith(
            f'resources/models/{stock}.model/') and o['position'] == render['position']]
        assert {o['lib_name'].split('/')[-1] for o in collisions} == {'collision', 'walker_collision'}
        assert all(o[k] == render[k] for o in collisions for k in ('rotation', 'scale'))
