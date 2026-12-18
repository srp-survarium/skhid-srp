"""Waterlogged supplies caught in the stone at the radio and the quarantine line.

A small atlas reserves the top for ruled paper and open-weave cotton. The
bottom strip holds the brass terminals, dark insulation and collected water.
The render meshes share their hosts' transforms, visibility and LODs.
"""
from math import cos, hypot, pi, sin, tau
from random import Random

import bcw
from membrane import Format, Noise, block, dds, mips, normals, normal_block
from pavement import blank, grey, saturate

MATERIAL = 'level/09/srp/ward'
PAPER = (.029, .028, .579, .684)
LINEN = (.644, .026, .972, .684)
BRASS = (.035, .759, .267, .959)
RUBBER = (.338, .759, .563, .959)
WATER = (.649, .756, .965, .972)


def tint(u, v, wash, fleck, fibre):
    # The paper was one of a stack of carbon copies. A run of tally
    # marks ends part-way down the sheet. No modern legible text.
    if v < .718:
        if u < .611:
            x, y = 256*u, 256*v
            wet = hypot(x-38, y-164)+6*wash+2*fleck
            fold = max(0., 1-abs(x-78+.84*wash)/2)
            ruled = (17 < x < 139 and 31 < y < 159 and
                     ((y-31) % 12 < 1.26 or min(abs(x-t) for t in (18, 38, 84, 138)) < .83))
            stroke = 44 < x < 79 and 34 < y < 129 and (y-34) % 12 < 8
            tally = stroke and (x+.26*y+.47*wash) % 7 < 2.07
            count = 88 < x < 125 and 34 < y < 98 and (y-34) % 12 < 8
            ink = .35*ruled+.61*tally+.53*(count and (x-.72*y) % 12 < 1.9)
            ink += .62*(17 < x < 65 and 17 < y < 23 and int(x+.16*y) % 5 < 3)
            ink += .54*(abs(hypot(x-119, y-130)-13) < 1.74 and fleck < .51)
            value = .733-.28*(wet < 76)-.10*(abs(wet-75) < 4)+.097*fold
            value -= ink*saturate(.91+.42*fleck+.22*fibre)
            relief = .058*fold-.013*ink+.037*fleck
        else:
            # Fraying weft, oxides where the old clamp wrapped around it.
            weave = sin(u*395)*cos(v*487)
            stain = hypot(3*u-2.46, 1.4*v-.67)+.046*wash+.025*fleck
            value = .67+.066*weave-.34*saturate((.27-stain)*8)
            value -= .29*(abs(u-.72-.003*wash) < .009)
            relief = .14*weave+.035*fleck
        return saturate(value+.107*wash+.071*fleck+.064*fibre), relief+.047*fibre, .84
    if u < .611:
        oxide = saturate(.34+.68*fleck+.25*fibre)
        value = (.59-.33*oxide if u < .305 else .16+.079*oxide)+.09*wash
        return saturate(value+.068*fibre), .117*oxide+.046*fibre, .31+.47*oxide
    # A film on standing water, too dark to read as a clean mirror.
    ring = hypot(1.11*(u-.792), 1.53*(v-.876))+.013*wash
    film = saturate((ring-.114)*20)
    return .124+.09*film+.033*wash+.016*fleck, .008*wash+.03*film, .093+.29*film


def ochre(t):
    return round(t*30) << 11 | round(t**1.12*56) << 5 | round(t**1.21*23)


def build_files(stock):
    n = 256
    tones, height, rough = blank(n), blank(n), blank(n)
    rng = Random('listening post / carbon paper')
    cloud = Noise(rng, 9, 9)
    grit = Noise(rng, 63, 63)
    for y in range(n):
        for x in range(n):
            u, v = (x+.5)/n, (y+.5)/n
            values = tint(u, v, cloud(u, v), grit(u, v), rng.uniform(-1, 1))
            tones[y][x], height[y][x], rough[y][x] = values
    instance = bcw.load(stock / 'material_instances/props/kitchen/dishes.material')
    effect = instance['material']['g_stage']['effect']
    base = stock / 'textures/anomaly/anomaly_stalactite.options'
    linear = bcw.load(base)
    linear['options']['srgb'] = 0
    files = {}
    for channel, suffix, data, options in (
            ('diffuse', '', dds(n, mips(tones), lambda ts: block(ts, ochre)), base.read_bytes()),
            ('normal', '_nmap', dds(n, normals(height), normal_block, Format.NORMAL),
             (stock / 'textures/tiled/concrete/concrete_03_nmap.options').read_bytes()),
            ('roughness', '_smap', dds(n, mips(rough), lambda ts: block(ts, grey), Format.MASK),
             bcw.dump(linear))):
        path = MATERIAL + suffix
        effect['texture_'+channel]['value'] = path
        files['textures/'+path+'.dds'] = data
        files['textures/'+path+'.options'] = options
    effect['constant_specular_color_multiplier']['value'] = (.68, .64, .54)
    files['material_instances/'+MATERIAL+'.material'] = bcw.dump(instance)
    return files


def uv(region, s, t):
    l, top, r, bottom = region
    return l+s*(r-l), top+t*(bottom-top)


def point(p, y):
    return p.real, y, p.imag

def docket(surface, anchor, base, span, depth, cut, lod):
    """Raised crease, one turned corner and a ragged, grit-weighted outer edge."""
    along = -1j*span*depth/abs(span)
    n, m = ((13, 11), (8, 6), (4, 3))[lod]
    rows = []
    for j in range(m+1):
        t = j/m
        row = []
        for i in range(n+1):
            s = i/n
            tear = (.063+.054*sin(21*t+cut)+.034*sin(59*t))*s**6
            split = max(0., 1-abs(t-.64)*9)*s**9
            a = s-tear-.16*split
            b = t+.035*cos(37*s+cut)*(1.-t)**4
            p = anchor+(a-.5)*span+(b-.5)*along
            edge = max(0., 1.-9*abs(a-.508))
            turn = max(0., .82-b-2.7*a)
            h = base+.0034+.009*edge+.047*turn**2+.0023*sin(16*b+cut)*cos(13*a)
            h += .017*(a*b)**4
            row.append((point(p, h), uv(PAPER, .032+.958*a, .047+.92*b)))
        rows.append(row)
    surface.sheet(rows)
    # Thickened leaves along each torn edge. Return the underside into
    # the pavement so a lifted corner reads from a grazing angle too.
    for rim in (rows[0], rows[-1][::-1], [r[-1] for r in rows], [r[0] for r in rows[::-1]]):
        lower = [((x, base-.002, z), (u, v+.004)) for (x, _, z), (u, v) in rim]
        surface.sheet([lower, rim])


def winding(surface, centre, base, radius, height, inside, phase, region, lod):
    """An annulus with a shadowed bore and an uneven exposed winding."""
    n = (19, 11, 6)[lod]
    profile = ((inside, -.06), (inside, .96), (.6+.4*inside, 1.06),
               (.84+.16*inside, .99), (1., 1.), (1., -.05))
    if lod:
        profile = (profile[0], profile[1], profile[4], profile[5])
    rows = []
    for j, (r, y) in enumerate(profile):
        row = []
        for i in range(n+1):
            a = tau*i/n+phase
            p = centre+radius*(.997+.027*cos(3*a))*complex(cos(a), sin(a))*r
            h = base+height*(y+.032*sin(4*a+phase))
            row.append((point(p, h), uv(region, i/n, j/(len(profile)-1))))
        rows.append(row)
    surface.sheet(rows)


def gauze(surface, centre, base, angle, reach, lod):
    # The band peels off vertically at the side of the spool and flattens
    # as it runs across the slab. The torn end is encrusted in the crack.
    r, width = .048, .068
    winding(surface, centre, base, r, width, .32, angle, LINEN, lod)
    forward = complex(cos(angle), sin(angle))
    stations = ((-.04, .0, .0), (.033, -.003, .13), (.113, -.007, .42),
                (.22, -.016, .85), (.41, -.017, .99), (.61, -.002, 1.),
                (.74, .027, .84), (.83, .029, .97), (1., .013, 1.))
    if lod:
        stations = stations[::2]
    n = (10, 5, 3)[lod]
    rows, back = [], []
    for t, bend, fall in stations:
        row, underside = [], []
        for i in range(n+1):
            s = i/n
            lip = .053*(.4+sin(i*4.82))*max(0., t)**11
            d = t*reach-lip
            p = centre+forward*complex(d, r+bend+width*(s-.5)*sin(fall*pi*.5))
            h = base+.003+width*s*cos(fall*pi*.5)+.003*cos(s*10.+d*57)**2
            texel = uv(LINEN, s, .05+.83*t)
            row.append((point(p, h), texel))
            q = p+1j*forward*.003*cos(fall*pi*.5)
            underside.append((point(q, h-.004*sin(fall*pi*.5)), texel))
        rows.append(row)
        back.append(underside)
    surface.sheet(rows)
    # Give the bandage real thickness where it stands clear of the slab.
    surface.sheet([row[::-1] for row in back])
    surface.sheet([[front[-1], rear[-1]] for front, rear in zip(rows, back)])
    surface.sheet([[rear[0], front[0]] for front, rear in zip(rows, back)])
    surface.sheet([rows[-1], back[-1]])


def aerial(surface, origin, base, lod):
    # Two missing turns of red cable still hold the brass binding post.
    # A thin insulated lead curls away from the loose end under the set.
    plug = -10.438+12.944j-origin
    winding(surface, plug, base, .026, .019, .43, .29, BRASS, lod)
    lead = ((-10.975, 12.736), (-10.891, 12.75), (-10.823, 12.803),
            (-10.761, 12.837), (-10.693, 12.838), (-10.576, 12.816),
            (-10.51, 12.824), (-10.459, 12.873), (-10.442, 12.928))
    if lod:
        lead = lead[::2]
    path = [complex(*q)-origin for q in lead]
    rows = []
    for i, p in enumerate(path):
        delta = path[min(i+1, len(path)-1)]-path[max(0, i-1)]
        side = 1j*delta/abs(delta)
        row = []
        n = 6 if not lod else 3
        for j in range(n+1):
            a = pi*(.1-1.2*j/n)
            q = p-.007*side*cos(a)
            row.append((point(q, base+.002-.007*sin(a)), uv(RUBBER, j/n, i/(len(path)-1))))
        rows.append(row)
    surface.sheet(rows)


# Heights at the actual asphalt triangles. All strokes and wires belong
# to their host's render model. They never add shot or walker collision.
def records(surface, origin, lod):
    base = .5838
    docket(surface, -10.106+13.117j-origin, base, .151+.125j, .248, 1.2, lod)
    docket(surface, -10.082+13.439j-origin, base, .116-.048j, .156, 3.2, lod)
    aerial(surface, origin, base, lod)


def first_aid(surface, origin, lod):
    gauze(surface, -3.993+.041j-origin, .58113, -.81, .404, lod)
    if lod < 2:
        winding(surface, -3.796+.059j-origin, .58114, .019, .012, .73, 1.7, BRASS, lod)
        winding(surface, -3.756+.028j-origin, .58114, .013, .008, .62, .2, RUBBER, lod)


def oxygen(surface, origin, lod):
    # The large seal and its washer lie on the approach to the cylinder.
    winding(surface, 15.478-8.628j-origin, .5784, .041, .039, .58, .77, BRASS, lod)
    winding(surface, 15.589-8.692j-origin, .5784, .047, .013, .77, .44, RUBBER, lod)


def register(surface, origin, lod):
    # The western edge disappears where the sand has begun to creep
    # onto the asphalt. The same paper stock as the operator's log.
    docket(surface, 23.381-10.023j-origin, .57794, -.154+.091j, .215, .26, lod)


HOSTS = dict(fossil_cargo=records, fossil_hub=first_aid, fossil_wreck=oxygen, fossil_east=register)
